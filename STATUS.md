# Ask Hava build status

Updated 2026-12-14T18:21:50Z by runner 8a274907dd04 (actions).

**Building: T985 in progress since 17:53Z; 881 of 986 done; week 41% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 881 of 986 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 1: T985 claimed 17:53Z, lease until 20:58Z; lane 2: T685 claimed 17:51Z, lease until 21:17Z
- **Week:** 41% used, 109.2M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 18:21Z, 0 min before this update
- **Keeper:** last ran 14:33Z, next wake 17:15Z

## Needs attention
- BLOCKED T299: over budget: T299 worker stopped at budget: stop. Commits 78963abc4b (work) and 8a274907dd (pii sentinel fix) on claude/task/T299-ai-intake-wiring. ai_wiring tests: 10 pass; fmt and clippy clean; check_code_docs 0 problems. NOT run after the sentinel fix: bash scripts/prehandin.sh and --ally; existing inbound-route, web-chat and ai_budget suites. Diff about 1240 lines against the 600-line budget (test file 604 lines). No review done.; split the task or fix the plan, then run `python3 -m runner --requeue T299 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 14 problem(s) on tasks still to run (+100 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 1 | 38 min | 18:21Z | T299 worker stopped at budget: stop. Commits 78963abc4b (work) and 8a274907dd (pii sentinel fix) on claude/task/T299-ai- |
| T236 | AI-call budgets per conversation and per job, and no AI call | done | 4 | 104 min | 12:08Z | Budget stop with reviewer FINDINGS on head d27e24185f94ecfb6e3df59a4e491a412210d6fb. / 1. app/ai/src/tests/budget.rs:125 |
| T511 | docs/test-design.md: shared preambles compacted, entries and | proof_missing | 1 | 30 min | 09:01Z |  |
| T124 | Harness: task IDs take three or four digits, and T511 gets a | done | 1 | 52 min | 07:34Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | BLOCKED | 3 | 55 min | 06:26Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | QUEUED | 2 | 3 h 3 min | 04:40Z |  |
| T513 | docs/brains guides compacted, part 1: README, accessibility, | done | 4 | 36 min | 22:15Z | review_missing on 77f3c9942f20 (D-3728): not proven reviewed or worker-made / (b) ed7e082922eb T513 review: restore who  |
| T978 | Intake: carrier-only text pick provenance (W08) | done | 1 | 71 min | 21:20Z |  |
| T508 | Crate notes compacted: intake (D-3856) | done | 2 | 74 min | 20:25Z | Reviewer 2 on head 028d9909dd4b09a0a67f1013d133ac189ebf39d7: FINDINGS. In-place trims dropped facts held by no other lin |
| T236 | AI-call budgets per conversation and per job, and no AI call | BLOCKED | 1 | 2 min | 20:05Z |  |
| T513 | docs/brains guides compacted, part 1: README, accessibility, | BLOCKED | 3 | 24 min | 19:49Z |  |
| T551 | docs/brains guides compacted, part 2: legal, operator, payme | done | 2 | 57 min | 19:45Z | review_missing on cb08999bd137 (D-3728): not proven reviewed or worker-made / (b) 69a3c19327be T551: map: no --worker-ag |
| T628 | Crate notes compacted: server (D-3856) | done | 2 | 63 min | 18:59Z | Reviewer after the findings round (head 5002636ac5e700c68db10f8294a5bb476219b57c) ended FINDINGS: / 1. app/server/NOTES. |
| T513 | docs/brains guides compacted, part 1: README, accessibility, | QUEUED | 2 | 22 min | 18:55Z |  |
| T552 | docs/for-casey-review.md: settled items archived after the l | done | 3 | 43 min | 18:30Z | PLAN GAP: docs/for-casey-review.md:3795 (cited by kit/prompts/T237.md:100, kit/prompts/T578.md:9 and :69, kit/tasks.json |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 491 of 736 (66.7%) · partial 240 · unstarted 5
**Tasks merged (throughput only):** 881 of 986

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 14 | 14 | 1 | 29 |
| businesses | 39 | 18 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
| fees | 23 | 29 | 0 | 52 |
| intake | 25 | 19 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 32 | 13 | 0 | 45 |
| ops-recovery | 31 | 22 | 1 | 54 |
| privacy | 10 | 21 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 32 | 24 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 27 | 26 | 2 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 30 | 0 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-14T14:32:42Z (week)): week: 84.8M used, 109.2M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-28T07:58:29Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 13 of 122 done
- stage 7: 0 of 2 done
- stage checkpoint: 2 of 4 done
- stage kit: 14 of 15 done

## Running
- T985 (lease until 2026-12-14T20:58:37Z)
- lane 2: T685 (lease until 2026-12-14T21:17:52Z)

## Last usage reading
- {"task": "T299", "at": "2026-12-14T18:21:40Z", "input_tokens": 196, "cache_creation_input_tokens": 216268, "cache_read_input_tokens": 14370058, "output_tokens": 83330}
