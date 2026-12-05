# Ask Hava build status

Updated 2026-12-05T11:14:11Z by runner 5169e5186494 (actions).

**Building: T866 in progress since 09:24Z; 791 of 930 done; week 12% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 791 of 930 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T866 claimed 09:24Z, lease until 14:00Z
- **Week:** 12% used, 168.7M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 11:07Z, 6 min before this update
- **Keeper:** last ran 10:22Z, next wake 13:06Z

## Needs attention
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T736 (since 2026-12-05T11:14:06Z, no attempt used; a plan change fixes it): T736: dependency T719 is DONE but its owned file app/intake/src/request_wait.rs is not on main; T736: dependency T719 is DONE but its owned file tests/integration/tests/request_no_reply.rs is not on main
- PLAN GAP T892 (since 2026-12-05T11:14:06Z, no attempt used; a plan change fixes it): T892: dependency T719 is DONE but its owned file app/intake/src/request_wait.rs is not on main; T892: dependency T719 is DONE but its owned file tests/integration/tests/request_no_reply.rs is not on main
- Strict plan check red: 18 problem(s) on tasks still to run (+404 on DONE tasks); first: T704: stored context_pct 33% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T719 | intake: a request with no job yet gets INT-019's no-reply wa | done | 1 | 115 min | 10:19Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | QUEUED | 1 | 46 min | 09:12Z | Reviewer after findings round (head e96695c14864e1b8304307467154940ee91a17ba): FINDINGS. Privacy, INT-038: app/site/src/ |
| T860 | intake and site: the card on the chat page (step 12); the ti | done | 3 | 2 h 28 min | 07:18Z | PLAN GAP: outside ownership: app/messaging/src/update_emails.rs / T860 must add ("cards_out_web", Shape::Capped) to UPDA |
| T860 | intake and site: the card on the chat page (step 12); the ti | BLOCKED | 2 | 3 min | 03:28Z |  |
| T860 | intake and site: the card on the chat page (step 12); the ti | QUEUED | 1 | 113 min | 03:15Z |  |
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | done | 4 | 63 min | 00:34Z | Budget stop latched; runner smoke red on 867f7b898050: askhava-site lib test failed to compile: "error: queries overflow |
| T538 | runner (harness): a plan change's retype reaches kit-state,  | done | 1 | 54 min | 23:27Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 443 of 736 (60.2%) · partial 284 · unstarted 9
**Tasks merged (throughput only):** 791 of 930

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
- Pacing (session_reading 2026-12-05T09:14:26Z (week)): week: 25.3M used, 168.7M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-20T08:12:01Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 434 of 465 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T866 (lease until 2026-12-05T14:00:21Z)

## Last usage reading
- {"task": "T719", "at": "2026-12-05T10:19:15Z", "output_tokens": 51054, "cache_read_input_tokens": 7480530, "input_tokens": 245, "cache_creation_input_tokens": 248585}
