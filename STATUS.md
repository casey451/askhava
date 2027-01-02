# Laftly build status

Updated 2027-01-02T00:31:05Z by runner 7c2f96c7ba5e (actions).

**Idle since 00:31Z; 901 of 1281 done; week 11% used, resets Thu 2027-01-07 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 901 of 1281 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 00:31Z (no task in progress)
- **Week:** 11% used, 172.0M tokens left; resets Thu 2027-01-07 17:00Z (10:00 am Phoenix)
- **Last run:** 00:30Z, 0 min before this update
- **Keeper:** last ran 23:23Z, next wake 23:43Z

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T1090: MAIN RED / environment again: runner smoke on 7c2f96c7ba5e red with 65 failures, all in untouched runner tests (tests/test_runner_update_merge.py etc.): git rev-parse claude/kit-state and claude/task/K10-practice fail because the clone has only origin/claude/kit-state, no local branch. Same 65 failures as the two earlier attempts; D-7747 did not fix it. Not fixable inside T1090's ownership. T1090 itself: 7/7 new tests pass, reviewer APPROVED 7c2f96c7ba5e. Suites e2e/ally unavailable on this runner.; the last pre-hand-in gate before it: runner smoke red on 7c2f96c7ba5e (bash scripts/smoke.sh, D-3530):
en_fails[b] - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/kit-state']' returned non-ze
FAILED tests/test_runner_update_merge.py::test_update_branch_merges_main_into_the_reviewed_head_and_pushes_a_fast_forward - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task/K1
FAILED tests/test_runner_update_merge.py::test_a_reused_decision_number_or_a_real_conflict_is_reported_and_nothing_is_pushed - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task
FAILED tests/test_runner_update_merge.py::test_a_stale_lock_on_either_side_is_never_papered_over - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task/K10-practice']' returned no
FAILED tests/test_runner_update_merge.py::test_a_changed_lock_tool_on_either_side_makes_a_rewritten_lock_a_real_conflict - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task/K10
FAILED tests/test_runner_update_merge.py::test_a_doubled_cargo_key_or_an_edited_line_stays_a_real_conflict - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task/K10-practice']' r
FAILED tests/test_runner_update_merge.py::test_an_architecture_insertion_into_a_locked_section_stays_a_real_conflict - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task/K10-pra
FAILED tests/test_runner_update_merge.py::test_insertions_into_one_architecture_part_merge_mains_first_and_an_edit_stays_a_conflict - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'clau
FAILED tests/test_runner_update_merge.py::test_dotted_keys_from_both_sides_stay_a_real_conflict - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task/K10-practice']' returned non
FAILED tests/test_runner_update_merge.py::test_a_setext_heading_inside_an_insertion_stays_a_real_conflict_end_to_end - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/task/K10-pra
FAILED tests/test_runner_update_merge.py::test_a_hand_in_behind_main_pushes_the_reviewed_head_and_stage_cs_own_merge_in_one_push - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/
FAILED tests/test_runner_update_merge.py::test_a_hand_in_that_conflicts_with_main_pushes_the_reviewed_head_unmerged_as_before - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'claude/tas
FAILED tests/test_runner_update_merge.py::test_a_hand_in_not_behind_main_is_pushed_as_before - subprocess.CalledProcessError: Command '['git', 'show', 'claude/kit-state:kit/state.json']' returned non-
FAILED tests/test_runner_update_merge.py::test_the_hand_in_merge_passes_the_same_reviewed_plus_main_checks_and_a_tampered_one_does_not - subprocess.CalledProcessError: Command '['git', 'rev-parse', 'c
FAILED tests/test_runner_update_merge.py::test_a_refused_hand_in_merge_leaves_the_push_to_the_reviewed_head - subprocess.CalledProcessError: Command '['git', 'show', 'claude/kit-state:kit/state.json']
65 failed, 7458 passed, 21 skipped, 5 subtests passed in 349.11s (0:05:49)
- BLOCKED T1092: over budget: Reviewer findings at head dc6b47d36860f57d172f69dd222cc8519ac11bb5: app/intake/src/danger_line.rs:46 LINE_WORDS has "power line" but not "powerline"/"powerlines", so "the palm is touching the powerline" gets no tree line. Fix: add both spellings to LINE_WORDS and a test case in app/intake/src/tests/emergency.rs:1089 (a_tree_on_a_power_line_is_the_tree_line_only_when_the_list_is_clear). Minor, not findings: a retried business text in quiet hours returns before business_danger; "cocino con lumbre de leña" matches fire. Otherwise work complete, tests/clippy/fmt green. Worker hit budget: stop.; split the task or fix the plan, then run `python3 -m runner --requeue T1092 --plan-fix D-### --reason "..."` (D-6028)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1023 (since 2027-01-01T01:00:59Z, no attempt used; a plan change fixes it): T1023: not in kit/tasks.json

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 5 | 56 min | 00:31Z | MAIN RED / environment: runner smoke on 52d85e684a39 red with 65 failures, all in untouched runner tests (tests/test_run |
| T1092 | The 911 line for everyday Spanish, tree-on-power-line words, | BLOCKED | 3 | 99 min | 23:19Z | Reviewer findings at head dc6b47d36860f57d172f69dd222cc8519ac11bb5: app/intake/src/danger_line.rs:46 LINE_WORDS has "pow |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 4 | 48 min | 21:23Z |  |
| T1092 | The 911 line for everyday Spanish, tree-on-power-line words, | BLOCKED | 2 | 24 min | 20:21Z |  |
| T1090 | Safety texts: one that may not have gone is sent once more,  | BLOCKED | 3 | 49 min | 15:03Z |  |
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
