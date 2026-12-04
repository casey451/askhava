# Ask Hava build status

Updated 2026-12-04T14:12:22Z by runner 130bb3deb590 (actions).

**Building: T996 in progress since 14:00Z; 779 of 927 done; week 6% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 779 of 927 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T996 claimed 14:00Z, lease until 17:04Z; lane 2: T998 claimed 14:09Z, lease until 17:12Z
- **Week:** 6% used, 180.6M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 14:12Z, 0 min before this update
- **Keeper:** last ran 13:30Z, next wake 13:50Z

## Needs attention
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T999 (since 2026-12-04T13:37:15Z, no attempt used; a plan change fixes it): T999: prompt kit/prompts/T999.md is missing; run scripts/gen_prompts.py; T999: branch claude/task/T999-plan-health is named by its requirements, tests or reads, but neither it nor a dependency owns it and it does not exist yet
- Strict plan check red: 24 problem(s) on tasks still to run (+402 on DONE tasks); first: T704: stored context_pct 33% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T993 | privacy and intake: carrier picture text fetches, then reval | MERGE_PENDING | 2 | 82 min | 13:26Z | Ci: failure; Coverage: failure; Lint and slow tests: failure / Coverage failed at step: Branch coverage (cargo llvm-cov  |
| T894 | intake: job texts and quote updates find a job's request onl | BLOCKED | 1 | 32 min | 12:24Z | PLAN GAP: outside ownership: tests/integration/tests/accepted_quote_email.rs, tests/integration/tests/connect_moves.rs,  |
| T723 | intake: a job type still unsure after "Which fits best?" get | done | 1 | 113 min | 12:10Z |  |
| T996 | server and site: the guarded step-9 photo upload route on th | BLOCKED | 2 | 5 min | 11:38Z | PLAN GAP: outside ownership: tests/security/tests/auth_matrix.rs / tests/security/tests/auth_matrix.rs:~649 (td_sec_01)  |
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
| T874 | intake: a page variant of the last question (first name and  | done | 3 | 2 h 32 min | 23:12Z | Budget stop. Reviewer finding: app/intake/src/conversation.rs coverage below 84.0 floor (generic stop_with and ask_name_ |
| T995 | server tests: TD-PRIV-21's masking check counts `0199` only  | done | 1 | 39 min | 21:30Z |  |
| T874 | intake: a page variant of the last question (first name and  | BLOCKED | 2 | 4 h 14 min | 14:54Z |  |

### Plan and harness merges on main
- 18:32Z Harness: re-point the stale sole-word CANCEL mutant after T873 (D-6523) (#1758)

## Progress (requirements verified)

**Requirements verified:** 437 of 736 (59.4%) · partial 290 · unstarted 9
**Tasks merged (throughput only):** 779 of 927

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 10 | 16 | 3 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 20 | 15 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 12 | 31 | 1 | 44 |
| job-cards | 16 | 8 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 26 | 2 | 0 | 28 |
| messaging | 25 | 20 | 0 | 45 |
| ops-recovery | 29 | 24 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 30 | 26 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 23 | 29 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 29 | 3 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-04T13:29:31Z (week)): week: 13.4M used, 180.6M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-19T18:28:16Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 422 of 463 done
- stage 6: 0 of 112 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T996 (lease until 2026-12-04T17:04:42Z)
- lane 2: T998 (lease until 2026-12-04T17:12:22Z)

## Last usage reading
- {"task": "T993", "at": "2026-12-04T13:26:25Z", "cache_creation_input_tokens": 112531, "cache_read_input_tokens": 2382086, "input_tokens": 98, "output_tokens": 20258}
