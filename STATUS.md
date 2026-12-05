# Ask Hava build status

Updated 2026-12-05T01:37:57Z by runner e6f236b7b35e (actions).

**Building: T860 in progress since 01:21Z; 787 of 930 done; week 11% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 787 of 930 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T860 claimed 01:21Z, lease until 04:37Z
- **Week:** 11% used, 172.0M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 01:25Z, 12 min before this update
- **Keeper:** last ran 01:24Z, next wake 04:24Z

## Needs attention
- BLOCKED T749: stage proof missing (the proof waits for: stage 5's proof is recorded by hand (`python3 -m runner --record-proof 5 --evidence TEXT`) (its twin chaos run runs inside T126, not in nightly-main, and T125's no-Critical-or-High audit is a report))
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 21 problem(s) on tasks still to run (+403 on DONE tasks); first: T704: stored context_pct 33% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | done | 4 | 63 min | 00:34Z | Budget stop latched; runner smoke red on 867f7b898050: askhava-site lib test failed to compile: "error: queries overflow |
| T538 | runner (harness): a plan change's retype reaches kit-state,  | MERGE_PENDING | 1 | 54 min | 23:27Z |  |
| T997 | test: the remaining step-9 photo upload vectors over HTTP (T | done | 1 | 59 min | 23:23Z |  |
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | BLOCKED | 3 | 94 min | 22:38Z |  |
| T996 | server and site: the guarded step-9 photo upload route on th | done | 4 | 2 h 33 min | 21:08Z | PLAN GAP: outside ownership: tests/security/tests/auth_matrix.rs / tests/security/tests/auth_matrix.rs:~649 (td_sec_01)  |
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | QUEUED | 2 | 101 min | 20:51Z |  |
| T895 | intake: the guarded text sink queues only to the request's o | done | 1 | 61 min | 20:20Z |  |
| T894 | intake: job texts and quote updates find a job's request onl | done | 2 | 2 h 1 min | 18:09Z | PLAN GAP: outside ownership: tests/integration/tests/accepted_quote_email.rs, tests/integration/tests/connect_moves.rs,  |
| T749 | messaging: the unused `business_pick_waiting` text template  | proof_missing | 3 | 51 min | 16:41Z | runner smoke red on 4a9ce9b82ef5 (bash scripts/smoke.sh, D-3530): / running 13 tests / test td_pick_36_the_code_page_doe |
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | BLOCKED | 1 | 47 min | 16:27Z |  |
| T996 | server and site: the guarded step-9 photo upload route on th | check_failed | 3 | 82 min | 15:22Z |  |
| T999 | test: server fixtures open a job through begin_job so it is  | done | 1 | 57 min | 15:21Z |  |
| T998 | test: the remaining job-unsure vectors (two-job precedence,  | done | 1 | 36 min | 14:46Z |  |
| T993 | privacy and intake: carrier picture text fetches, then reval | done | 2 | 82 min | 13:26Z | Ci: failure; Coverage: failure; Lint and slow tests: failure / Coverage failed at step: Branch coverage (cargo llvm-cov  |
| T894 | intake: job texts and quote updates find a job's request onl | BLOCKED | 1 | 32 min | 12:24Z |  |
| T723 | intake: a job type still unsure after "Which fits best?" get | done | 1 | 113 min | 12:10Z |  |
| T996 | server and site: the guarded step-9 photo upload route on th | BLOCKED | 2 | 5 min | 11:38Z |  |
| T899 | intake: an age stop holds even when the request already clos | done | 5 | 60 min | 11:14Z | review_missing on 4905a37c120b (D-3728): not proven reviewed or worker-made / (b) 7f6c989b27a1 T899: D-6540 describes TD |
| T993 | privacy and intake: carrier picture text fetches, then reval | check_failed | 1 | 2 h 19 min | 10:36Z |  |
| T875 | intake: the card, the raw-address path and LIST on the page | done | 2 | 57 min | 09:04Z | Reviewer 2 on head c7cdade960a1d6c263bef6ba6d00da1ae404d3a8: FINDINGS. Test-coverage (compliance/licensing), app/intake/ |
| T996 | server and site: the guarded step-9 photo upload route on th | check_failed | 1 | 81 min | 08:26Z |  |
| T875 | intake: the card, the raw-address path and LIST on the page | QUEUED | 1 | 57 min | 07:52Z |  |
| T899 | intake: an age stop holds even when the request already clos | check_failed | 4 | 59 min | 07:21Z |  |
| T859 | intake and site: photo upload on the chat page for a web req | done | 2 | 52 min | 06:18Z | Budget stop during the smoke-red fix round. Head 56da7ffe83 on claude/task/T859-web-photo-upload. Reviewer approved 320f |
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 3 | 76 min | 06:02Z |  |
| T899 | intake: an age stop holds even when the request already clos | QUEUED | 2 | 65 min | 04:33Z |  |
| T859 | intake and site: photo upload on the chat page for a web req | BLOCKED | 1 | 88 min | 04:26Z |  |
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 1 | 7 min | 03:05Z |  |
| T858 | intake: the web request answers the remaining question steps | done | 1 | 91 min | 02:12Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 443 of 736 (60.2%) · partial 284 · unstarted 9
**Tasks merged (throughput only):** 787 of 930

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 10 | 16 | 3 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 20 | 15 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 14 | 29 | 1 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 26 | 2 | 0 | 28 |
| messaging | 26 | 19 | 0 | 45 |
| ops-recovery | 30 | 23 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 30 | 26 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 28 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 29 | 3 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-05T00:49:12Z (week)): week: 22.0M used, 172.0M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-20T02:03:44Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 430 of 465 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T860 (lease until 2026-12-05T04:37:57Z)

## Last usage reading
- {"task": "T718", "at": "2026-12-05T00:34:55Z", "cache_read_input_tokens": 3216188, "cache_creation_input_tokens": 144517, "input_tokens": 113, "output_tokens": 20361}
