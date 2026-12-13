# Ask Hava build status

Updated 2026-12-13T03:58:12Z by runner c19598c0712d (actions).

**Building: T975 in progress since 02:03Z; 868 of 983 done; week 26% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 868 of 983 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 1: T975 claimed 02:03Z, lease until 06:26Z
- **Week:** 26% used, 141.2M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 03:58Z, 0 min before this update
- **Keeper:** last ran 03:50Z, next wake 06:29Z

## Needs attention
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 14 problem(s) on tasks still to run (+77 on DONE tasks); first: T499: stored context_pct 14% but it measures 22%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T499 | Docs tooling (harness): lossless compaction check and writin | QUEUED | 1 | 24 min | 03:57Z | Second reviewer (head c19598c0712d6e95dd8ecdebae77f2cf6a5a7f7c) FINDINGS: / F1 (correctness) scripts/check_doc_compactio |
| T498 | Documentation efficiency audit: inventory, measure and plan  | done | 1 | 55 min | 03:06Z |  |
| T620 | validate_tasks (harness): a named list of Phase 2 tasks may  | done | 1 | 52 min | 23:39Z |  |
| T126 | Stage 5 cleanup: dead code, duplicates, docs up to date (end | proof_missing | 2 | 62 min | 18:16Z | runner smoke red on 212ab420a3d7 (bash scripts/smoke.sh, D-3530): / test td_ai_32_a_bad_field_keeps_the_values ... ok /  |
| T126 | Stage 5 cleanup: dead code, duplicates, docs up to date (end | QUEUED | 1 | 53 min | 17:04Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | done | 4 | 44 min | 15:46Z | review_missing on a36e7c18ccd9 (D-3728): not proven reviewed or worker-made / (b) 85cca0286b81 T125 review: P3-06 names  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | BLOCKED | 3 | 14 min | 13:14Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | QUEUED | 2 | 13 min | 12:57Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | BLOCKED | 1 | 11 min | 04:49Z |  |
| T550 | Fresh Opus audit, part 2 of 3: intake, businesses, messaging | done | 3 | 53 min | 04:13Z | review_missing on 572c71c80bb0 (D-3728): not proven reviewed or worker-made / (b) 572c71c80bb0 T550 review: P2-17 fold m |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 489 of 736 (66.4%) · partial 240 · unstarted 7
**Tasks merged (throughput only):** 868 of 983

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
- Pacing (session_reading 2026-12-13T03:20:59Z (week)): week: 52.8M used, 141.2M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-26T15:39:10Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 1 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 1 of 2 done
- stage kit: 14 of 15 done

## Running
- T975 (lease until 2026-12-13T06:26:10Z)

## Last usage reading
- {"task": "T499", "at": "2026-12-13T03:57:17Z", "cache_read_input_tokens": 3912183, "output_tokens": 70088, "input_tokens": 137, "cache_creation_input_tokens": 210450}
