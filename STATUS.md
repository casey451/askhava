# Ask Hava build status

Updated 2026-12-04T12:27:33Z by runner 45372b6f1f3a (actions).

**Building: T993 in progress since 12:03Z; 778 of 926 done; week 5% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 778 of 926 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 3: T993 claimed 12:03Z, lease until 15:14Z
- **Week:** 5% used, 181.4M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 12:27Z, 0 min before this update
- **Keeper:** last ran 12:26Z, next wake 15:16Z

## Needs attention
- BLOCKED T894: plan gap reported: PLAN GAP: outside ownership: tests/integration/tests/accepted_quote_email.rs, tests/integration/tests/connect_moves.rs, tests/integration/tests/vault_phone_grant_review.rs, tests/integration/tests/vault_release_races.rs (and probably app/server/tests/*). These fixtures link a job to its request only through a job.% answer (accepted_quote_email.rs:104-112 record_answer job.hvac.p0; connect_moves.rs:163; vault_phone_grant_review.rs:577; vault_release_races.rs:301) and never write intake.request_job. D-6038 forbids resolving by that answer. On the branch accepted_quote_email fails (td_pick_42...,; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T894 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T996: plan gap reported: PLAN GAP: outside ownership: tests/security/tests/auth_matrix.rs
tests/security/tests/auth_matrix.rs:~649 (td_sec_01) treats every `.route(` in app/**/src as served and demands a `yes` row in docs/architecture.md section 13 for POST /request/photos; app/server/tests/route_wiring.rs:12-13 (D-6036) forbids a `yes` row for a route not mounted in build_router, and T996 must keep the row `| POST | /request/photos | site | T801 |` with the route unmounted. T996 does not own auth_matrix.rs (owned by T088, T231, T302, T308, T348, T489, T766). Smallest plan change: T996 also owns auth_matrix.rs so a pr; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T996 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T894 (since 2026-12-04T12:24:12Z, no attempt used; a plan change fixes it): outside ownership: tests/integration/tests/accepted_quote_email.rs, tests/integration/tests/connect_moves.rs, tests/integration/tests/vault_phone_grant_review.rs, tests/integration/tests/vault_release_races.rs (and probably app/server/tests/*). These fixtures link a job to its request only through a job.% answer (accepted_quote_email.rs:104-112 record_answer job.hvac.p0; connect_moves.rs:163; vault_phone_grant_review.rs:577; vault_release_races.rs:301) and never write intake.request_job. D-6038 forbids resolving by that answer. On the branch accepted_quote_email fails (td_pick_42..., line 312, 3 passed 1 failed); on origin/main 4 passed. Reviewer counted 18 failures across the four files. Smallest plan change: add these fixtures to T894's owned files, or a harness task, to write request_job the way set_first_job does. Confirmed by a second reviewer.
- PLAN GAP T996 (since 2026-12-04T11:38:30Z, no attempt used; a plan change fixes it): outside ownership: tests/security/tests/auth_matrix.rs
- Strict plan check red: 25 problem(s) on tasks still to run (+396 on DONE tasks); first: T704: stored context_pct 33% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T894 | intake: job texts and quote updates find a job's request onl | BLOCKED | 1 | 32 min | 12:24Z | PLAN GAP: outside ownership: tests/integration/tests/accepted_quote_email.rs, tests/integration/tests/connect_moves.rs,  |
| T723 | intake: a job type still unsure after "Which fits best?" get | MERGE_PENDING | 1 | 113 min | 12:10Z |  |
| T996 | server and site: the guarded step-9 photo upload route on th | BLOCKED | 2 | 5 min | 11:38Z | PLAN GAP: outside ownership: tests/security/tests/auth_matrix.rs / tests/security/tests/auth_matrix.rs:~649 (td_sec_01)  |
| T899 | intake: an age stop holds even when the request already clos | done | 5 | 60 min | 11:14Z | review_missing on 4905a37c120b (D-3728): not proven reviewed or worker-made / (b) 7f6c989b27a1 T899: D-6540 describes TD |
| T993 | privacy and intake: carrier picture text fetches, then reval | check_failed | 1 | 2 h 19 min | 10:36Z | Ci: failure; Coverage: failure; Lint and slow tests: failure / Coverage failed at step: Branch coverage (cargo llvm-cov  |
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
**Tasks merged (throughput only):** 778 of 926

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
- Pacing (session_reading 2026-12-04T11:40:35Z (week)): week: 12.6M used, 181.4M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-19T16:15:02Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 421 of 462 done
- stage 6: 0 of 112 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 3: T993 (lease until 2026-12-04T15:14:31Z)

## Last usage reading
- {"task": "T894", "at": "2026-12-04T12:24:12Z", "cache_creation_input_tokens": 150189, "cache_read_input_tokens": 3704335, "input_tokens": 157, "output_tokens": 26170}
