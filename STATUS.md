# Laftly build status

Updated 2027-01-01T20:37:47Z by runner 830d573c4005 (actions).

**Building: T1090 in progress since 20:35Z; 901 of 1281 done; week 10% used, resets Thu 2027-01-07 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 901 of 1281 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 1: T1090 claimed 20:35Z, lease until 23:35Z
- **Week:** 10% used, 174.0M tokens left; resets Thu 2027-01-07 17:00Z (10:00 am Phoenix)
- **Last run:** 20:26Z, 11 min before this update
- **Keeper:** last ran 20:25Z, next wake 20:45Z

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T1092: plan gap reported: PLAN GAP: app/portals/src/data_download/tests.rs:331 is owned by no task T1092 can touch, and it builds laftly_catalog::api::Question field by field (no ..Default). T1092 rule 4 adds `danger: Vec<u32>` to Question in app/catalog/src/question_bank.rs, so that initializer fails E0063 (missing field `danger`) and breaks cargo clippy --workspace --all-targets. Smallest plan change: let T1092 change that file (share or own it) to add one line, `danger: Vec::new(),`. Reviewer confirmed: no in-ownership fix exists; only this one literal found by grep. Worker's other work (word lists moved, rules 1-5,; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1092 --plan-fix D-### --reason "..."` (D-2859)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1023 (since 2027-01-01T01:00:59Z, no attempt used; a plan change fixes it): T1023: not in kit/tasks.json

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1092 | The 911 line for everyday Spanish, tree-on-power-line words, | BLOCKED | 2 | 24 min | 20:21Z | PLAN GAP: app/portals/src/data_download/tests.rs:331 is owned by no task T1092 can touch, and it builds laftly_catalog:: |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 3 | 49 min | 15:03Z | MAIN RED / environment: runner smoke on 52d85e684a39 red with 65 failures, all in untouched runner tests (tests/test_run |
| T1090 | Safety texts: one that may not have gone is sent once more,  | QUEUED | 2 | 45 min | 13:41Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | QUEUED | 1 | 71 min | 12:44Z |  |
| T1092 | The 911 line for everyday Spanish, tree-on-power-line words, | BLOCKED | 1 | 2 min | 10:59Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 199 of 770 (25.8%) · partial 533 · unstarted 38
**Tasks merged (throughput only):** 901 of 1281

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
- Pacing (session_reading 2027-01-01T20:23:11Z (week)): week: 20.0M used, 174.0M left, resets 2027-01-07T17:00:00Z; projected finish 2027-02-22T23:59:05Z.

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
- T1090 (lease until 2027-01-01T23:35:35Z)

## Last usage reading
- {"task": "T1092", "at": "2027-01-01T20:21:32Z", "input_tokens": 138, "output_tokens": 51814, "cache_creation_input_tokens": 180162, "cache_read_input_tokens": 6412778}
