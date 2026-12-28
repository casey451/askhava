# Laftly build status

Updated 2026-12-28T12:10:07Z by runner 1dfd11d0ec50 (manual).

**Idle since 15:54Z; 901 of 1051 done; week 77% used, resets Thu 2026-12-24 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 901 of 1051 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 15:54Z (no task in progress)
- **Week:** 77% used, 40.0M tokens left; resets Thu 2026-12-24 17:00Z (10:00 am Phoenix)
- **Last run:** 01:23Z, 10 h 46 min before this update
- **Keeper:** last ran 14:50Z, next wake 15:10Z
- **WARNING:** no runner cycle logged for over 90 minutes before this update

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 26 problem(s) on tasks still to run (+206 on DONE tasks); first: T635: stored context_pct 37% but it measures 21%; regenerate

## Last 24 hours
- no attempt ended in the last 24 hours

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 430 of 763 (56.4%) · partial 302 · unstarted 31
**Tasks merged (throughput only):** 901 of 1051

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 1 | 36 |
| ai | 15 | 13 | 1 | 29 |
| businesses | 35 | 22 | 2 | 59 |
| calls | 18 | 7 | 1 | 26 |
| consent | 22 | 13 | 1 | 36 |
| fees | 18 | 34 | 2 | 54 |
| intake | 21 | 23 | 1 | 45 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 24 | 24 | 0 | 48 |
| lifecycle | 23 | 5 | 0 | 28 |
| messaging | 29 | 16 | 1 | 46 |
| ops-recovery | 32 | 21 | 1 | 54 |
| privacy | 8 | 24 | 6 | 38 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 24 | 32 | 1 | 57 |
| recurring | 10 | 1 | 0 | 11 |
| security | 19 | 34 | 10 | 63 |
| terms | 27 | 8 | 0 | 35 |
| website | 28 | 2 | 2 | 32 |
| wording | 26 | 6 | 1 | 33 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-20T12:41:42Z (week)): week: 154.0M used, 40.0M left, resets 2026-12-24T17:00:00Z; projected finish 2027-01-03T22:46:49Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 21 of 127 done
- stage 7: 0 of 2 done
- stage checkpoint: 13 of 16 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T1000", "at": "2026-12-20T14:46:52Z", "cache_read_input_tokens": 18557527, "cache_creation_input_tokens": 278963, "output_tokens": 88559, "input_tokens": 254}
