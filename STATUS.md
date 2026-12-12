# Ask Hava build status

Updated 2026-12-12T18:56:38Z by runner 4db9706ebaf2 (manual).

**Idle since 18:28Z; 865 of 982 done; week 25% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 865 of 982 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 18:28Z (no task in progress)
- **Week:** 25% used, 146.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 18:42Z, 14 min before this update
- **Keeper:** last ran 18:41Z, next wake 00:21Z

## Needs attention
- BLOCKED T126: stage proof missing (the proof waits for: stage 5's proof is recorded by hand (`python3 -m runner --record-proof 5 --evidence TEXT`) (its twin chaos run runs inside T126, not in nightly-main, and T125's no-Critical-or-High audit is a report))
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 7 problem(s) on tasks still to run (+74 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T126 | Stage 5 cleanup: dead code, duplicates, docs up to date (end | proof_missing | 2 | 62 min | 18:16Z | runner smoke red on 212ab420a3d7 (bash scripts/smoke.sh, D-3530): / test td_ai_32_a_bad_field_keeps_the_values ... ok /  |
| T126 | Stage 5 cleanup: dead code, duplicates, docs up to date (end | QUEUED | 1 | 53 min | 17:04Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | done | 4 | 44 min | 15:46Z | review_missing on a36e7c18ccd9 (D-3728): not proven reviewed or worker-made / (b) 85cca0286b81 T125 review: P3-06 names  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | BLOCKED | 3 | 14 min | 13:14Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | QUEUED | 2 | 13 min | 12:57Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | BLOCKED | 1 | 11 min | 04:49Z |  |
| T550 | Fresh Opus audit, part 2 of 3: intake, businesses, messaging | done | 3 | 53 min | 04:13Z | review_missing on 572c71c80bb0 (D-3728): not proven reviewed or worker-made / (b) 572c71c80bb0 T550 review: P2-17 fold m |
| T550 | Fresh Opus audit, part 2 of 3: intake, businesses, messaging | QUEUED | 2 | 23 min | 03:09Z |  |
| T549 | Fresh Opus audit, part 1 of 3: payments, picks, quotes, jobs | done | 1 | 49 min | 02:29Z |  |
| T550 | Fresh Opus audit, part 2 of 3: intake, businesses, messaging | BLOCKED | 1 | 10 min | 01:52Z |  |
| T972 | Stage 5 scan-driven cleanup: server | done | 1 | 73 min | 00:21Z |  |
| T698 | Stage 5 scan-driven cleanup: the cross-shard, privacy and re | done | 1 | 82 min | 20:32Z |  |
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | done | 4 | 65 min | 19:14Z | Reviewer after the findings round, head 2330cf778addcc6ad27d47c6c833d76bd1cf8a11, ended FINDINGS: / - tests/e2e/sentinel |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 489 of 736 (66.4%) · partial 240 · unstarted 7
**Tasks merged (throughput only):** 865 of 982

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
- Pacing (session_reading 2026-12-12T17:05:42Z (week)): week: 48.0M used, 146.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-26T06:13:23Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 508 of 509 done
- stage 6: 0 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T126", "at": "2026-12-12T18:16:38Z", "cache_read_input_tokens": 5050976, "output_tokens": 37579, "cache_creation_input_tokens": 184274, "input_tokens": 210}
