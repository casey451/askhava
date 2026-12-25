# Laftly build status

Updated 2026-12-25T21:07:02Z by runner d8f33e14865b (manual).

**Idle since 15:54Z; 901 of 1011 done; week 77% used, resets Thu 2026-12-24 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 901 of 1011 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 15:54Z (no task in progress)
- **Week:** 77% used, 40.0M tokens left; resets Thu 2026-12-24 17:00Z (10:00 am Phoenix)
- **Last run:** 14:54Z, 6 h 12 min before this update
- **Keeper:** last ran 14:50Z, next wake 15:10Z
- **WARNING:** no runner cycle logged for over 90 minutes before this update

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T1020: plan gap reported: PLAN GAP: tests/test_runner_hermes_intake.py:175 owned by T1019/T1021, not T1020, asserts hermes_switch(kit/runner.json) is False. T1020 Goal item (4) sets kit/runner.json hermes_intake to true and requires existing runner tests to pass unchanged; both cannot hold. Reviewer confirmed (kit/prompts/T1020.md:9, kit/runner.json:161, tests/test_runner_hermes_intake.py:174-175; D-7458 says that test stays unowned and unchanged). Smallest fix: give T1020 ownership of tests/test_runner_hermes_intake.py only to change line 175 to is True and rename the test. Worker also noted: cycle.Config cannot gain ; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1020 --plan-fix D-### --reason "..."` (D-2859)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 33 problem(s) on tasks still to run (+255 on DONE tasks); first: T704: stored context_pct 39% but it measures 44%; regenerate

## Last 24 hours
- no attempt ended in the last 24 hours

### Plan and harness merges on main
- 17:46Z Plan: a safe email mode for the test site (D-7668) (#2443)
- 22:25Z Plan: automatic job confirmation, with its seven bug fixes (D-7655) (#2411)

## Progress (requirements verified)

**Requirements verified:** 481 of 737 (65.3%) · partial 251 · unstarted 5
**Tasks merged (throughput only):** 901 of 1011

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 15 | 13 | 1 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 22 | 22 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 24 | 24 | 0 | 48 |
| lifecycle | 26 | 2 | 0 | 28 |
| messaging | 32 | 13 | 0 | 45 |
| ops-recovery | 32 | 21 | 1 | 54 |
| privacy | 11 | 21 | 0 | 32 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 31 | 25 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 29 | 2 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 30 | 0 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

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
