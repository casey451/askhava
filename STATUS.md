# Laftly build status

Updated 2027-01-02T09:27:27Z by runner 84554cd456c5 (actions).

**Idle since 09:26Z; 902 of 1282 done; week 11% used, resets Thu 2027-01-07 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 902 of 1282 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 09:26Z (no task in progress)
- **Week:** 11% used, 172.0M tokens left; resets Thu 2027-01-07 17:00Z (10:00 am Phoenix)
- **Last run:** 09:07Z, 20 min before this update
- **Keeper:** last ran 07:11Z, next wake 07:31Z

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1023 (since 2027-01-01T01:00:59Z, no attempt used; a plan change fixes it): T1023: not in kit/tasks.json
- PLAN GAP T1311 (since 2027-01-02T07:41:17Z, no attempt used; a plan change fixes it): T1311: dependency T1092 is DONE but its owned file app/intake/src/emergency/word_lists.rs is not on main; T1311: dependency T1092 is DONE but its owned file app/intake/src/danger_line.rs is not on main; T1311: dependency T1092 is DONE but its owned file tests/integration/tests/emergency_words_wider.rs is not on main
- PLAN GAP T1315 (since 2027-01-02T07:41:17Z, no attempt used; a plan change fixes it): T1315: dependency T1092 is DONE but its owned file app/intake/src/emergency/word_lists.rs is not on main; T1315: dependency T1092 is DONE but its owned file app/intake/src/danger_line.rs is not on main; T1315: dependency T1092 is DONE but its owned file tests/integration/tests/emergency_words_wider.rs is not on main

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1090 | Safety texts: one that may not have gone is sent once more,  | MERGE_PENDING | 6 | 105 min | 09:26Z | MAIN RED / environment: runner smoke on 52d85e684a39 red with 65 failures, all in untouched runner tests (tests/test_run |
| T1092 | The 911 line for everyday Spanish, and the tree-on-power-lin | done | 4 | 2 h 15 min | 05:21Z | Reviewer findings at head dc6b47d36860f57d172f69dd222cc8519ac11bb5: app/intake/src/danger_line.rs:46 LINE_WORDS has "pow |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 5 | 56 min | 00:31Z |  |
| T1092 | The 911 line for everyday Spanish, and the tree-on-power-lin | BLOCKED | 3 | 99 min | 23:19Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 4 | 48 min | 21:23Z |  |
| T1092 | The 911 line for everyday Spanish, and the tree-on-power-lin | BLOCKED | 2 | 24 min | 20:21Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 3 | 49 min | 15:03Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | QUEUED | 2 | 45 min | 13:41Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | QUEUED | 1 | 71 min | 12:44Z |  |
| T1092 | The 911 line for everyday Spanish, and the tree-on-power-lin | BLOCKED | 1 | 2 min | 10:59Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 199 of 770 (25.8%) · partial 533 · unstarted 38
**Tasks merged (throughput only):** 902 of 1282

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 22 | 13 | 1 | 36 |
| ai | 10 | 18 | 1 | 29 |
| businesses | 14 | 43 | 4 | 61 |
| calls | 17 | 8 | 1 | 26 |
| consent | 8 | 27 | 1 | 36 |
| fees | 2 | 50 | 3 | 55 |
| intake | 8 | 36 | 1 | 45 |
| job-cards | 7 | 17 | 0 | 24 |
| licensing | 10 | 38 | 0 | 48 |
| lifecycle | 7 | 21 | 0 | 28 |
| messaging | 19 | 26 | 3 | 48 |
| ops-recovery | 9 | 44 | 2 | 55 |
| privacy | 5 | 27 | 6 | 38 |
| quiet-hours | 4 | 5 | 0 | 9 |
| quotes-pick | 5 | 51 | 2 | 58 |
| recurring | 2 | 9 | 0 | 11 |
| security | 11 | 42 | 10 | 63 |
| terms | 19 | 16 | 0 | 35 |
| website | 9 | 21 | 2 | 32 |
| wording | 11 | 21 | 1 | 33 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2027-01-02T07:09:51Z (week)): week: 22.0M used, 172.0M left, resets 2027-01-07T17:00:00Z; projected finish 2027-02-23T12:24:18Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 22 of 412 done
- stage 7: 0 of 2 done
- stage checkpoint: 13 of 18 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T1090", "at": "2027-01-02T09:26:20Z", "cache_creation_input_tokens": 169632, "output_tokens": 45536, "cache_read_input_tokens": 6786534, "input_tokens": 177}
