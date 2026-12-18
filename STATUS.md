# Ask Hava build status

Updated 2026-12-18T21:13:36Z by runner 408b3e35ebae (actions).

**Building: T299 in progress since 21:08Z; 895 of 1001 done; week 33% used, resets Thu 2026-12-24 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 895 of 1001 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 1: T299 claimed 21:08Z, lease until 00:08Z
- **Week:** 33% used, 128.0M tokens left; resets Thu 2026-12-24 17:00Z (10:00 am Phoenix)
- **Last run:** 21:02Z, 11 min before this update
- **Keeper:** last ran 20:15Z, next wake 01:55Z

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 7 problem(s) on tasks still to run (+120 on DONE tasks); first: T511: stored context_pct 63% but it measures 68%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 6 | 2 min | 18:24Z | PLAN GAP: branch does not continue WIP. kit/prompts/T299.md:9 (D-7307) says attempt 6 continues reviewer-approved WIP cl |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 493 of 736 (67.0%) · partial 238 · unstarted 5
**Tasks merged (throughput only):** 895 of 1001

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 15 | 13 | 1 | 29 |
| businesses | 41 | 16 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
| fees | 23 | 29 | 0 | 52 |
| intake | 23 | 21 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 32 | 13 | 0 | 45 |
| ops-recovery | 32 | 21 | 1 | 54 |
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
- Pacing (session_reading 2026-12-18T20:14:07Z (week)): week: 66.0M used, 128.0M left, resets 2026-12-24T17:00:00Z; projected finish 2027-01-02T05:23:22Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 18 of 127 done
- stage 7: 0 of 2 done
- stage checkpoint: 10 of 13 done
- stage kit: 14 of 15 done

## Running
- T299 (lease until 2026-12-19T00:08:11Z)

## Last usage reading
- {"task": "T299", "at": "2026-12-18T18:24:37Z", "cache_creation_input_tokens": 23747, "input_tokens": 4, "cache_read_input_tokens": 16917, "output_tokens": 1121}
