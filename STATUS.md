# Ask Hava build status

Updated 2026-12-05T03:29:42Z by runner 496856792b68 (actions).

**Idle since 03:28Z; 789 of 930 done; week 11% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 789 of 930 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 03:28Z (no task in progress)
- **Week:** 11% used, 172.0M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 03:29Z, 0 min before this update
- **Keeper:** last ran 03:18Z, next wake 03:38Z

## Needs attention
- BLOCKED T860: plan gap reported: PLAN GAP: outside ownership: app/messaging/src/update_emails.rs
T860 must add ("cards_out_web", Shape::Capped) to UPDATE_TEXTS (app/quotes/src/update_texts.rs, TD-TXT-25). tests/integration/tests/update_email_sends.rs:339 (td_txt_39_the_update_lists_split_update_texts) requires UPDATE_TEXTS ids == UPDATE_TEMPLATES + TEXT_ONLY_UPDATES (app/messaging/src/update_emails.rs:43, :49, owned by T876 per D-5995, not shared with T860). Adding the entry fails that test (the previous attempt's smoke red). Fix: T860 owns/shares update_emails.rs to add cards_out_web (and cards_out_web_page_email if kept) to; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T860 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T860 (since 2026-12-05T03:28:50Z, no attempt used; a plan change fixes it): outside ownership: app/messaging/src/update_emails.rs
- Strict plan check red: 18 problem(s) on tasks still to run (+403 on DONE tasks); first: T704: stored context_pct 33% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T860 | intake and site: the card on the chat page (step 12); the ti | BLOCKED | 2 | 3 min | 03:28Z | PLAN GAP: outside ownership: app/messaging/src/update_emails.rs / T860 must add ("cards_out_web", Shape::Capped) to UPDA |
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
| T993 | privacy and intake: carrier picture text fetches, then reval | check_failed | 1 | 2 h 19 min | 10:36Z |  |
| T875 | intake: the card, the raw-address path and LIST on the page | done | 2 | 57 min | 09:04Z | Reviewer 2 on head c7cdade960a1d6c263bef6ba6d00da1ae404d3a8: FINDINGS. Test-coverage (compliance/licensing), app/intake/ |
| T996 | server and site: the guarded step-9 photo upload route on th | check_failed | 1 | 81 min | 08:26Z |  |
| T875 | intake: the card, the raw-address path and LIST on the page | QUEUED | 1 | 57 min | 07:52Z |  |
| T899 | intake: an age stop holds even when the request already clos | check_failed | 4 | 59 min | 07:21Z |  |
| T859 | intake and site: photo upload on the chat page for a web req | done | 2 | 52 min | 06:18Z | Budget stop during the smoke-red fix round. Head 56da7ffe83 on claude/task/T859-web-photo-upload. Reviewer approved 320f |
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 3 | 76 min | 06:02Z |  |
| T899 | intake: an age stop holds even when the request already clos | QUEUED | 2 | 65 min | 04:33Z |  |
| T859 | intake and site: photo upload on the chat page for a web req | BLOCKED | 1 | 88 min | 04:26Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 443 of 736 (60.2%) · partial 284 · unstarted 9
**Tasks merged (throughput only):** 789 of 930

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
- Pacing (session_reading 2026-12-05T03:17:09Z (week)): week: 22.0M used, 172.0M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-20T00:43:28Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 432 of 465 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T860", "at": "2026-12-05T03:28:50Z", "input_tokens": 36, "output_tokens": 6725, "cache_creation_input_tokens": 54837, "cache_read_input_tokens": 444426}
