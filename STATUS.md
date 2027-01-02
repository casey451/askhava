# Laftly build status

Updated 2027-01-02T01:52:15Z by runner 8e1e552bd5f1 (manual).

**Idle since 00:31Z; 901 of 1282 done; week 11% used, resets Thu 2027-01-07 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 901 of 1282 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 00:31Z (no task in progress)
- **Week:** 11% used, 172.0M tokens left; resets Thu 2027-01-07 17:00Z (10:00 am Phoenix)
- **Last run:** 00:45Z, 66 min before this update
- **Keeper:** last ran 00:33Z, next wake 00:53Z

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T1092: over budget: Reviewer findings at head dc6b47d36860f57d172f69dd222cc8519ac11bb5: app/intake/src/danger_line.rs:46 LINE_WORDS has "power line" but not "powerline"/"powerlines", so "the palm is touching the powerline" gets no tree line. Fix: add both spellings to LINE_WORDS and a test case in app/intake/src/tests/emergency.rs:1089 (a_tree_on_a_power_line_is_the_tree_line_only_when_the_list_is_clear). Minor, not findings: a retried business text in quiet hours returns before business_danger; "cocino con lumbre de leña" matches fire. Otherwise work complete, tests/clippy/fmt green. Worker hit budget: stop.; split the task or fix the plan, then run `python3 -m runner --requeue T1092 --plan-fix D-### --reason "..."` (D-6028)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1023 (since 2027-01-01T01:00:59Z, no attempt used; a plan change fixes it): T1023: not in kit/tasks.json

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 5 | 56 min | 00:31Z | MAIN RED / environment: runner smoke on 52d85e684a39 red with 65 failures, all in untouched runner tests (tests/test_run |
| T1092 | The 911 line for everyday Spanish, and the tree-on-power-lin | BLOCKED | 3 | 99 min | 23:19Z | Reviewer findings at head dc6b47d36860f57d172f69dd222cc8519ac11bb5: app/intake/src/danger_line.rs:46 LINE_WORDS has "pow |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 4 | 48 min | 21:23Z |  |
| T1092 | The 911 line for everyday Spanish, and the tree-on-power-lin | BLOCKED | 2 | 24 min | 20:21Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 3 | 49 min | 15:03Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | QUEUED | 2 | 45 min | 13:41Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | QUEUED | 1 | 71 min | 12:44Z |  |
| T1092 | The 911 line for everyday Spanish, and the tree-on-power-lin | BLOCKED | 1 | 2 min | 10:59Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 770 (0.0%) · partial 732 · unstarted 38
**Tasks merged (throughput only):** 901 of 1282

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 1 | 36 |
| ai | 0 | 28 | 1 | 29 |
| businesses | 0 | 57 | 4 | 61 |
| calls | 0 | 25 | 1 | 26 |
| consent | 0 | 35 | 1 | 36 |
| fees | 0 | 52 | 3 | 55 |
| intake | 0 | 44 | 1 | 45 |
| job-cards | 0 | 24 | 0 | 24 |
| licensing | 0 | 48 | 0 | 48 |
| lifecycle | 0 | 28 | 0 | 28 |
| messaging | 0 | 45 | 3 | 48 |
| ops-recovery | 0 | 53 | 2 | 55 |
| privacy | 0 | 32 | 6 | 38 |
| quiet-hours | 0 | 9 | 0 | 9 |
| quotes-pick | 0 | 56 | 2 | 58 |
| recurring | 0 | 11 | 0 | 11 |
| security | 0 | 53 | 10 | 63 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 2 | 32 |
| wording | 0 | 32 | 1 | 33 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2027-01-01T23:21:04Z (week)): week: 22.0M used, 172.0M left, resets 2027-01-07T17:00:00Z; projected finish 2027-02-23T03:02:59Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 21 of 411 done
- stage 7: 0 of 2 done
- stage checkpoint: 13 of 18 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T1090", "at": "2027-01-02T00:31:04Z", "cache_read_input_tokens": 6106657, "cache_creation_input_tokens": 174540, "input_tokens": 170, "output_tokens": 46494}
