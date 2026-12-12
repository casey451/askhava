# Ask Hava build status

Updated 2026-12-12T02:31:47Z by runner 9b81b47eadf6 (actions).

**Idle since 02:29Z; 862 of 982 done; week 21% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 862 of 982 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 02:29Z (no task in progress)
- **Week:** 21% used, 153.6M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 02:31Z, 0 min before this update
- **Keeper:** last ran 02:31Z, next wake 02:51Z

## Needs attention
- BLOCKED T550: over budget: Worker hit budget: stop. Committed b112e7dbbe docs/audits/phase1-audit-part-2.md (P2-01..P2-14, no Critical/High; one Medium). prehandin and prehandin --ally not run. Not reviewed: message-log retention, inbox dedupe query, parts of intake/businesses/calls, job_texts consent race. Missing Ci E2e/Ally run IDs on audited SHA for D-7034.; split the task or fix the plan, then run `python3 -m runner --requeue T550 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 6 problem(s) on tasks still to run (+71 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T549 | Fresh Opus audit, part 1 of 3: payments, picks, quotes, jobs | MERGE_PENDING | 1 | 49 min | 02:29Z |  |
| T550 | Fresh Opus audit, part 2 of 3: intake, businesses, messaging | BLOCKED | 1 | 10 min | 01:52Z | Worker hit budget: stop. Committed b112e7dbbe docs/audits/phase1-audit-part-2.md (P2-01..P2-14, no Critical/High; one Me |
| T972 | Stage 5 scan-driven cleanup: server | done | 1 | 73 min | 00:21Z |  |
| T698 | Stage 5 scan-driven cleanup: the cross-shard, privacy and re | done | 1 | 82 min | 20:32Z |  |
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | done | 4 | 65 min | 19:14Z | Reviewer after the findings round, head 2330cf778addcc6ad27d47c6c833d76bd1cf8a11, ended FINDINGS: / - tests/e2e/sentinel |
| T971 | Stage 5 scan-driven cleanup: all app crates except server | done | 1 | 89 min | 17:54Z |  |
| T855 | j1_full and j1_j2_web_email: wait for the worker before the  | done | 1 | 49 min | 15:14Z |  |
| T809 | English /request shows the English consent first, the Spanis | done | 4 | 58 min | 15:12Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | check_failed | 3 | 65 min | 08:09Z |  |
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | QUEUED | 2 | 29 min | 06:50Z |  |
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | QUEUED | 1 | 45 min | 06:09Z |  |
| T968 | Privacy sentinel: full J2 journey | done | 5 | 56 min | 04:08Z | PLAN GAP: outside ownership: tests/e2e/j2_full.ts / tests/e2e/j2_full.ts:108,393,447 belongs to T851/T970/T960, not T968 |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 486 of 736 (66.0%) · partial 243 · unstarted 7
**Tasks merged (throughput only):** 862 of 982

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
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 32 | 24 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 27 | 26 | 2 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 28 | 2 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-12T00:56:14Z (week)): week: 40.4M used, 153.6M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-25T14:05:58Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 505 of 509 done
- stage 6: 0 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T549", "at": "2026-12-12T02:29:12Z", "input_tokens": 180, "output_tokens": 36496, "cache_creation_input_tokens": 214159, "cache_read_input_tokens": 7211669}
