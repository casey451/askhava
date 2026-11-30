# Ask Hava build status

Updated 2026-11-30T13:17:28Z by runner 4c361cfd9d34 (actions).

**Building: T898 in progress since 13:03Z; 716 of 846 done; week 50% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 716 of 846 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T898 claimed 13:03Z, lease until 16:17Z
- **Week:** 50% used, 94.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 13:05Z, 12 min before this update
- **Keeper:** last ran 12:25Z, next wake 12:45Z

## Needs attention
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T903 (since 2026-11-30T13:03:52Z, no attempt used; a plan change fixes it): T903: dependency T888 is DONE but its owned file runner/handin_suites.py is not on main; T903: dependency T888 is DONE but its owned file tests/test_runner_handin_suites.py is not on main
- PLAN GAP T908 (since 2026-11-30T13:03:52Z, no attempt used; a plan change fixes it): T908: dependency T888 is DONE but its owned file runner/handin_suites.py is not on main; T908: dependency T888 is DONE but its owned file tests/test_runner_handin_suites.py is not on main
- Strict plan check red: 11 problem(s) on tasks still to run (+360 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T888 | runner (harness): the runner runs E2e and Ally at hand-in wh | done | 1 | 69 min | 12:23Z |  |
| T911 | privacy: the street, house and code scans never cross a sent | done | 1 | 71 min | 10:35Z |  |
| T914 | runner (harness): a merged pull request's run hands over to  | done | 1 | 35 min | 08:43Z |  |
| T905 | privacy: the scrubber never cuts a stated age after "I'm" as | done | 1 | 58 min | 07:27Z |  |
| T913 | runner (harness): an unread main is re-read at 10, 20 and 40 | done | 1 | 43 min | 05:14Z |  |
| T887 | runner (harness): a flat worker budget per attempt, measured | done | 1 | 39 min | 03:55Z |  |
| T889 | runner (harness): the over-budget and suites-failed outcomes | done | 1 | 29 min | 02:38Z |  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | done | 5 | 28 min | 23:58Z | Reviewer after the findings round still ended REVIEW-VERDICT: FINDINGS (head 5f5be9b6d662125f41c513474efac4f10426cee1).  |
| T910 | runner (harness): every finished smoke exit but 0 is red, an | done | 1 | 30 min | 22:21Z |  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | check_failed | 4 | 41 min | 21:02Z |  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | BLOCKED | 3 | 31 min | 18:20Z |  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | QUEUED | 2 | 24 min | 17:37Z |  |
| T909 | runner cache (harness): the dev profile drops debug info so  | done | 1 | 56 min | 16:10Z |  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | QUEUED | 1 | 20 min | 15:05Z |  |
| T907 | Tests (harness): TD-OPS-20's help-email leak scan ignores th | done | 1 | 2 h 4 min | 13:59Z |  |

### Plan and harness merges on main
- 13:16Z Plan: two lanes (D-6144); DRAFTS-10 and DRAFTS-11 wired (D-6145, D-6146) (#1598)
- 06:51Z Plan: clear T914's plan gap by dropping D-723 and D-2007 from its decisions (D-6128) (#1592)
- 04:51Z Plan: Fable efficiency rulings (T914, Sonnet for T880/T761, bundling rule); DRAFTS-5 to 9 wired (D-6115, D-6117) (#1590)
- 02:36Z Plan: T913, PF-NEXT8F/CR-T910 fixes (D-6103); speed and token plan, DRAFTS-3/4B (D-6104) (#1584)
- 02:28Z Plan: PF-AGE-V3 and AGE-RECHECK child-safety fixes for T905, T911, T898, T912, T899, T906; DRAFTS-4A (D-6102) (#1582)
- 23:49Z Plan: pre-claim drafts for T888, T902–T904 (D-6100); PF-NEXT8D/8E fixes and Fable's rulings (D-6101) (#1581)
- 22:45Z Plan: ignore RUSTSEC-2026-0620 (curve25519-dalek AVX-512; the bug's operation is never used) and T886 plan fix (D-6094) (#1577)
- 20:33Z Plan: pre-claim drafts for T910, T889, T887 (D-6093) (#1575)
- 19:48Z Plan: T886 last-attempt hardening (D-6092) (#1574)
- 18:47Z Plan: T886 .md-only doc fixes and PF-NEXT8C fixes (D-6091) (#1572)
- 18:32Z Plan: age-stop second pre-flight — scrubber sentence boundary, T898 split (D-6090) (#1571)
- 17:54Z Plan: PF-NEXT8B and CR-T884 fixes, new T910 smoke exit verdict (D-6089) (#1570)
- 17:24Z Plan: age-stop pre-flight fixes for T905, T898, T899, T906 (D-6087) (#1568)
- 17:09Z Plan: T908 narrowed chance rerun + T824 page-session check (D-6086) (#1567)
- 15:04Z Plan: T909 dev profile without debug info, so the smoke cache fits (D-6075) (#1564)

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 727 · unstarted 9
**Tasks merged (throughput only):** 716 of 846

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 0 | 35 |
| ai | 0 | 26 | 3 | 29 |
| businesses | 0 | 57 | 1 | 58 |
| calls | 0 | 25 | 0 | 25 |
| consent | 0 | 35 | 0 | 35 |
| fees | 0 | 52 | 0 | 52 |
| intake | 0 | 43 | 1 | 44 |
| job-cards | 0 | 24 | 0 | 24 |
| licensing | 0 | 48 | 0 | 48 |
| lifecycle | 0 | 28 | 0 | 28 |
| messaging | 0 | 45 | 0 | 45 |
| ops-recovery | 0 | 53 | 1 | 54 |
| privacy | 0 | 31 | 0 | 31 |
| quiet-hours | 0 | 9 | 0 | 9 |
| quotes-pick | 0 | 56 | 0 | 56 |
| recurring | 0 | 11 | 0 | 11 |
| security | 0 | 52 | 3 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-11-30T12:24:59Z (week)): week: 100.0M used, 94.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-12T13:37:26Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 359 of 418 done
- stage 6: 0 of 76 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T898 (lease until 2026-11-30T16:17:28Z)

## Last usage reading
- {"task": "T888", "at": "2026-11-30T12:23:16Z", "cache_creation_input_tokens": 343735, "input_tokens": 261, "cache_read_input_tokens": 10447132, "output_tokens": 115428}
