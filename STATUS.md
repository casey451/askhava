# Ask Hava build status

Updated 2026-12-13T17:40:56Z by runner e7a7253a75e9 (actions).

**Building: T513 in progress since 17:14Z; 872 of 983 done; week 33% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 872 of 983 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 2: T513 claimed 17:14Z, lease until 20:30Z; lane 3: T977 claimed 16:46Z, lease until 20:12Z; lane 4: T508 claimed 16:59Z, lease until 20:38Z
- **Week:** 33% used, 128.2M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 17:40Z, 0 min before this update
- **Keeper:** last ran 17:40Z, next wake 18:00Z

## Needs attention
- BLOCKED T552: plan gap reported: PLAN GAP: docs/for-casey-review.md:3795 (cited by kit/prompts/T237.md:100, kit/prompts/T578.md:9 and :69, kit/tasks.json:41539, docs/handoff/drafts/GROK-PF5/FABLE-RULINGS.md:75) and :3785 (docs/handoff/drafts/CI-SPEED/CI-SPEED-findings.md:120) sit inside the second-to-last section (line 3769, Texting registration plan); the last section (3918) must stay. Nothing is movable. Reviewer confirmed at head e7a7253a75e928a6496a9db69635a4e06eeb64e7.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T552 --plan-fix D-### --reason "..."` (D-2859)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T511 (since 2026-12-13T16:46:04Z, no attempt used; a plan change fixes it): T511: measures 70% of the context window, over its 65% limit; T511: dependency T499 is DONE but its owned file scripts/check_doc_compaction.py is not on main; T511: dependency T499 is DONE but its owned file tests/test_check_doc_compaction.py is not on main
- Strict plan check red: 16 problem(s) on tasks still to run (+87 on DONE tasks); first: T508: stored context_pct 25% but it measures 29%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T551 | docs/brains guides compacted, part 2: legal, operator, payme | QUEUED | 1 | 21 min | 17:38Z | review_missing on cb08999bd137 (D-3728): not proven reviewed or worker-made / (b) 69a3c19327be T551: map: no --worker-ag |
| T628 | Crate notes compacted: server (D-3856) | QUEUED | 1 | 35 min | 17:34Z | Reviewer after the findings round (head 5002636ac5e700c68db10f8294a5bb476219b57c) ended FINDINGS: / 1. app/server/NOTES. |
| T552 | docs/for-casey-review.md: settled items archived after the l | BLOCKED | 2 | 2 min | 17:05Z | PLAN GAP: docs/for-casey-review.md:3795 (cited by kit/prompts/T237.md:100, kit/prompts/T578.md:9 and :69, kit/tasks.json |
| T552 | docs/for-casey-review.md: settled items archived after the l | QUEUED | 1 | 5 min | 16:59Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | done | 6 | 48 min | 15:39Z | Reviewer after the findings round (head be53b5a0535eec6941ed385ed8b9a217bb0cc241) FINDINGS: / F1: scripts/check_doc_comp |
| T977 | Web chat: registered opaque attribution only (W07) | check_failed | 1 | 92 min | 15:38Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T980 | Web chat: bounded form fields and transcript (W06) | done | 2 | 59 min | 10:50Z | Reviewer after fix round, head ee956eb4809e9d1f1497064962bae188b47c0db2, FINDINGS: / 1. app/site/src/chat.rs:558-559 box |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 5 | 26 min | 09:47Z |  |
| T980 | Web chat: bounded form fields and transcript (W06) | QUEUED | 1 | 42 min | 09:35Z |  |
| T976 | Web chat: browser ownership and pre-code admission (W04–W05) | done | 1 | 101 min | 07:31Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 4 | 31 min | 06:41Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 3 | 24 min | 05:40Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | QUEUED | 2 | 27 min | 04:36Z |  |
| T975 | Web chat: atomic identity and code challenge lifecycle (W01– | done | 1 | 2 h 0 min | 04:04Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | QUEUED | 1 | 24 min | 03:57Z |  |
| T498 | Documentation efficiency audit: inventory, measure and plan  | done | 1 | 55 min | 03:06Z |  |
| T620 | validate_tasks (harness): a named list of Phase 2 tasks may  | done | 1 | 52 min | 23:39Z |  |
| T126 | Stage 5 cleanup: dead code, duplicates, docs up to date (end | proof_missing | 2 | 62 min | 18:16Z | runner smoke red on 212ab420a3d7 (bash scripts/smoke.sh, D-3530): / test td_ai_32_a_bad_field_keeps_the_values ... ok /  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 489 of 736 (66.4%) · partial 240 · unstarted 7
**Tasks merged (throughput only):** 872 of 983

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 14 | 12 | 3 | 29 |
| businesses | 39 | 18 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
| fees | 23 | 29 | 0 | 52 |
| intake | 24 | 20 | 0 | 44 |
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
| terms | 34 | 1 | 0 | 35 |
| website | 30 | 0 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-13T17:06:14Z (week)): week: 65.8M used, 128.2M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-27T05:30:22Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 5 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 1 of 2 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T513 (lease until 2026-12-13T20:30:28Z)
- lane 3: T977 (lease until 2026-12-13T20:12:28Z)
- lane 4: T508 (lease until 2026-12-13T20:38:28Z)

## Last usage reading
- {"task": "T551", "at": "2026-12-13T17:38:52Z", "input_tokens": 227, "cache_read_input_tokens": 6557348, "output_tokens": 54328, "cache_creation_input_tokens": 254491}
