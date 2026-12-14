# Ask Hava build status

Updated 2026-12-14T09:24:15Z by runner 5919a9cf129e (actions).

**Idle since 09:01Z; 880 of 984 done; week 39% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 880 of 984 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 09:01Z (no task in progress)
- **Week:** 39% used, 116.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 09:23Z, 0 min before this update
- **Keeper:** last ran 09:24Z, next wake 15:04Z

## Needs attention
- BLOCKED T236: over budget: Budget stop with reviewer FINDINGS on head d27e24185f94ecfb6e3df59a4e491a412210d6fb.
1. app/ai/src/tests/budget.rs:125: the "a new day resets hers" assertion cannot fail. Rewrite exactly 'day:' || HER || ':' || <Arizona today> to yesterday and assert rows_affected() == 1 before rewriting, so the date-keyed row is proven to exist.
2. tests/integration/tests/ai_budget.rs:408 and :414: the shared-budget case passes even if read_message drops the contact (app/intake/src/service.rs:1923 contact: None), because both reads are on the same conversation. Attach the verified session to a second conversa; split the task or fix the plan, then run `python3 -m runner --requeue T236 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 14 problem(s) on tasks still to run (+94 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T511 | docs/test-design.md: shared preambles compacted, entries and | proof_missing | 1 | 30 min | 09:01Z |  |
| T124 | Harness: task IDs take three or four digits, and T511 gets a | done | 1 | 52 min | 07:34Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | BLOCKED | 3 | 55 min | 06:26Z | Budget stop with reviewer FINDINGS on head d27e24185f94ecfb6e3df59a4e491a412210d6fb. / 1. app/ai/src/tests/budget.rs:125 |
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
| T977 | Web chat: registered opaque attribution only (W07) | done | 2 | 64 min | 17:50Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T513 | docs/brains guides compacted, part 1: README, accessibility, | QUEUED | 1 | 35 min | 17:50Z |  |
| T508 | Crate notes compacted: intake (D-3856) | QUEUED | 1 | 41 min | 17:41Z |  |
| T551 | docs/brains guides compacted, part 2: legal, operator, payme | QUEUED | 1 | 21 min | 17:38Z |  |
| T628 | Crate notes compacted: server (D-3856) | QUEUED | 1 | 35 min | 17:34Z |  |
| T552 | docs/for-casey-review.md: settled items archived after the l | BLOCKED | 2 | 2 min | 17:05Z |  |
| T552 | docs/for-casey-review.md: settled items archived after the l | QUEUED | 1 | 5 min | 16:59Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | done | 6 | 48 min | 15:39Z | Reviewer after the findings round (head be53b5a0535eec6941ed385ed8b9a217bb0cc241) FINDINGS: / F1: scripts/check_doc_comp |
| T977 | Web chat: registered opaque attribution only (W07) | check_failed | 1 | 92 min | 15:38Z |  |
| T980 | Web chat: bounded form fields and transcript (W06) | done | 2 | 59 min | 10:50Z | Reviewer after fix round, head ee956eb4809e9d1f1497064962bae188b47c0db2, FINDINGS: / 1. app/site/src/chat.rs:558-559 box |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 5 | 26 min | 09:47Z |  |
| T980 | Web chat: bounded form fields and transcript (W06) | QUEUED | 1 | 42 min | 09:35Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 491 of 736 (66.7%) · partial 238 · unstarted 7
**Tasks merged (throughput only):** 880 of 984

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 14 | 12 | 3 | 29 |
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
- Pacing (session_reading 2026-12-14T07:52:42Z (week)): week: 78.0M used, 116.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-27T21:00:44Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 12 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 2 of 3 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T511", "at": "2026-12-14T09:01:03Z", "input_tokens": 37, "cache_read_input_tokens": 390396, "output_tokens": 5302, "cache_creation_input_tokens": 58376}
