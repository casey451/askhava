# Ask Hava build status

Updated 2026-11-30T23:34:09Z by runner 409cc10d48c5 (actions).

**Building: T922 in progress since 23:08Z; 723 of 855 done; week 57% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 723 of 855 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T922 claimed 23:08Z, lease until 02:31Z
- **Week:** 57% used, 80.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 23:33Z, 0 min before this update
- **Keeper:** last ran 23:00Z, next wake 23:20Z

## Needs attention
- BLOCKED T849: Ci: failure; Python: failure
Python failed at step: Unit, contract and drill tests (pytest)
WARN T799: goal 7173 chars, over the 5500 cap (state or base unread)
WARN T817: goal 9356 chars, over the 5500 cap (state or base unread)
WARN T820: goal 6941 chars, over the 5500 cap (state or base unread)
WARN T843: goal 13750 chars, over the 5500 cap (state or base unread)
WARN T856: goal 5669 chars, over the 5500 cap (state or base unread)
WARN T867: goal 6176 chars, over the 5500 cap (state or base unread)
WARN T878: goal 8222 chars, over the 5500 cap (state or base unread)
ERROR T920: stale, differs from the template output
checked 855 prompts, 1 problems
=========================== short test summary info ============================
FAILED tests/test_gen_prompts.py::test_real_prompts_are_current - AssertionError: assert 1 == 0
 +  where 1 = <function main at 0x722ceb4f0cc0>(['--root', '/home/runner/work/askhava/askhava', '--check'])
 +    where <function main at 0x722ceb4f0cc0> = gp.main
1 failed, 6314 passed, 20 skipped in 333.99s (0:05:33)
##[error]Process completed with exit code 1.
Ci failed at step: All five jobs passed
Checks: success, Lint and slow tests: success, Python: failure, Coverage: success, E2e: success
##[error]Process completed with exit code 1.
- BLOCKED T919: plan gap reported: PLAN GAP: app/intake/src/tests/age_stop_review_missed.rs:157 (T918's test, not owned by T919) pins ("I'm 12, minutes away", U13) in KEPT_UNTIL_T919, checked by td_int_61_age_stop_review_missed_kept_until_t919; kit/prompts/T919.md:9,11 and docs/handoff/drafts/AGEFIX/RULINGS.md:24 require AGE2-017 to return None. Smallest plan change: give T919 ownership of age_stop_review_missed.rs (move that one row to its false-stop rows, with a decisions.md entry). The other three rows stay Under13 (RULINGS.md section 5). Reviewer confirmed.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T919 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 7 problem(s) on tasks still to run (+369 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T919 | intake: the own-age stop stops purging adults on non-age num | BLOCKED | 1 | 2 min | 22:59Z | PLAN GAP: app/intake/src/tests/age_stop_review_missed.rs:157 (T918's test, not owned by T919) pins ("I'm 12, minutes awa |
| T921 | runner (harness): fail closed on sensitive or unknown review | MERGE_PENDING | 1 | 50 min | 22:25Z |  |
| T918 | intake: the own-age stop never panics on a cut-off sentence  | done | 1 | 62 min | 21:55Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | check_failed | 6 | 75 min | 20:43Z | PLAN GAP: tests/e2e/j1_homeowner.spec.ts:302 (not owned by T849; the per-IP limit is in app/portals/src/pick_flow.rs:846 |
| T917 | privacy: the scrubber's age guard never lets a phone or addr | done | 2 | 90 min | 20:12Z | Reviewer 2 on head 01222a4bc7afb6c4a84712392fa72ad423ae249f: both earlier findings fixed, but two new findings: / 1. app |
| T890 | e2e (harness): j1_homeowner in `late`, `ownerSql` dated at ` | done | 1 | 83 min | 19:00Z |  |
| T917 | privacy: the scrubber's age guard never lets a phone or addr | QUEUED | 1 | 66 min | 18:32Z |  |
| T898 | intake: the INT-038 age check reads every own-age and school | done | 2 | 57 min | 16:46Z | Second reviewer (head 5ed57f061ff6e5aa60039ffefa03b0a4d6eea025) finding: app/intake/src/age.rs:601 (strict_end) and AFTE |
| T904 | runner (harness): the hand-off carries effort for the worker | done | 1 | 37 min | 16:19Z |  |
| T898 | intake: the INT-038 age check reads every own-age and school | QUEUED | 1 | 40 min | 15:38Z |  |
| T903 | runner (harness): the reviewer after a findings round review | done | 1 | 33 min | 14:55Z |  |
| T908 | runner (harness): a chance red in a test the task never touc | done | 1 | 36 min | 14:01Z |  |
| T888 | runner (harness): the runner runs E2e and Ally at hand-in wh | done | 1 | 69 min | 12:23Z |  |
| T911 | privacy: the street, house and code scans never cross a sent | done | 1 | 71 min | 10:35Z |  |
| T914 | runner (harness): a merged pull request's run hands over to  | done | 1 | 35 min | 08:43Z |  |
| T905 | privacy: the scrubber never cuts a stated age after "I'm" as | done | 1 | 58 min | 07:27Z |  |
| T913 | runner (harness): an unread main is re-read at 10, 20 and 40 | done | 1 | 43 min | 05:14Z |  |
| T887 | runner (harness): a flat worker budget per attempt, measured | done | 1 | 39 min | 03:55Z |  |
| T889 | runner (harness): the over-budget and suites-failed outcomes | done | 1 | 29 min | 02:38Z |  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | done | 5 | 28 min | 23:58Z | Reviewer after the findings round still ended REVIEW-VERDICT: FINDINGS (head 5f5be9b6d662125f41c513474efac4f10426cee1).  |

### Plan and harness merges on main
- 21:59Z Plan: T920 drops its line cite into the shared lib.rs; T849 plan fix (D-6207) (#1615)
- 20:10Z Plan: T922, T923 texting-rule fixes, vectors first (D-6192) (#1609)
- 19:47Z Plan: T918, T919, T921 in claim_first right after T917 (D-6191) (#1608)
- 19:37Z Plan: AGEFIX T918/T919 (D-6186); DRAFTS-16 + T920 (D-6187); T921 (D-6188); D-6189 (#1606)
- 17:49Z Plan: delta re-review on (D-6173); T917 acceptance fixes (D-6174); TOKEN-STUDY rulings (D-6175) (#1603)
- 15:52Z Plan: DRAFTS-12/13 wired, T915/T916/T917 added, T898 retry findings (D-6157 to D-6166) (#1599)
- 13:16Z Plan: two lanes (D-6144); DRAFTS-10 and DRAFTS-11 wired (D-6145, D-6146) (#1598)
- 06:51Z Plan: clear T914's plan gap by dropping D-723 and D-2007 from its decisions (D-6128) (#1592)
- 04:51Z Plan: Fable efficiency rulings (T914, Sonnet for T880/T761, bundling rule); DRAFTS-5 to 9 wired (D-6115, D-6117) (#1590)
- 02:36Z Plan: T913, PF-NEXT8F/CR-T910 fixes (D-6103); speed and token plan, DRAFTS-3/4B (D-6104) (#1584)
- 02:28Z Plan: PF-AGE-V3 and AGE-RECHECK child-safety fixes for T905, T911, T898, T912, T899, T906; DRAFTS-4A (D-6102) (#1582)
- 23:49Z Plan: pre-claim drafts for T888, T902–T904 (D-6100); PF-NEXT8D/8E fixes and Fable's rulings (D-6101) (#1581)

## Progress (requirements verified)

**Requirements verified:** 467 of 736 (63.5%) · partial 260 · unstarted 9
**Tasks merged (throughput only):** 723 of 855

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 30 | 5 | 0 | 35 |
| ai | 11 | 15 | 3 | 29 |
| businesses | 36 | 21 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 14 | 21 | 0 | 35 |
| fees | 24 | 28 | 0 | 52 |
| intake | 11 | 32 | 1 | 44 |
| job-cards | 16 | 8 | 0 | 24 |
| licensing | 40 | 8 | 0 | 48 |
| lifecycle | 23 | 5 | 0 | 28 |
| messaging | 23 | 22 | 0 | 45 |
| ops-recovery | 37 | 16 | 1 | 54 |
| privacy | 13 | 18 | 0 | 31 |
| quiet-hours | 2 | 7 | 0 | 9 |
| quotes-pick | 38 | 18 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 26 | 26 | 3 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 31 | 1 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-11-30T22:59:34Z (week)): week: 114.0M used, 80.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-13T06:25:23Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 366 of 427 done
- stage 6: 0 of 76 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T922 (lease until 2026-12-01T02:31:57Z)

## Last usage reading
- {"task": "T919", "at": "2026-11-30T22:59:07Z", "cache_read_input_tokens": 610687, "output_tokens": 6168, "input_tokens": 31, "cache_creation_input_tokens": 115685}
