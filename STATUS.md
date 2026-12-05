# Ask Hava build status

Updated 2026-12-05T19:08:33Z by runner e95de9f7d724 (actions).

**Building: T736 in progress since 17:59Z; 793 of 933 done; week 14% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 793 of 933 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T736 claimed 17:59Z, lease until 22:08Z
- **Week:** 14% used, 164.8M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 18:58Z, 10 min before this update
- **Keeper:** last ran 18:46Z, next wake 21:38Z

## Needs attention
- BLOCKED T878: over budget: Budget stop after the fix round. Head 95ec4ded65 adds tests for the branches review 1 found untested (Text/Both while live, existing email kept, emergency path, answer after timer, Both with no sms record); task test 34/34, fmt and clippy clean. NOT done: bash scripts/prehandin.sh was still running at the stop, prehandin --ally not run, and the new head was not reviewed. Next attempt: run prehandin and prehandin --ally, then a reviewer on the new head.; split the task or fix the plan, then run `python3 -m runner --requeue T878 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 25 problem(s) on tasks still to run (+403 on DONE tasks); first: T704: stored context_pct 33% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T878 | intake: the web chat asks once how to send quote updates (Em | BLOCKED | 1 | 37 min | 18:32Z | Budget stop after the fix round. Head 95ec4ded65 adds tests for the branches review 1 found untested (Text/Both while li |
| T892 | intake: the web update choice's storage: step 11a's once-per | done | 1 | 60 min | 16:44Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | done | 2 | 3 h 7 min | 12:32Z | Reviewer after findings round (head e96695c14864e1b8304307467154940ee91a17ba): FINDINGS. Privacy, INT-038: app/site/src/ |
| T719 | intake: a request with no job yet gets INT-019's no-reply wa | done | 1 | 115 min | 10:19Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | QUEUED | 1 | 46 min | 09:12Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 448 of 736 (60.9%) · partial 280 · unstarted 8
**Tasks merged (throughput only):** 793 of 930

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 10 | 16 | 3 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 20 | 15 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 16 | 28 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 27 | 18 | 0 | 45 |
| ops-recovery | 30 | 23 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 30 | 26 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 28 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-05T17:49:08Z (week)): week: 29.2M used, 164.8M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-20T14:49:44Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 436 of 468 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T736 (lease until 2026-12-05T22:08:32Z)

## Last usage reading
- {"task": "T878", "at": "2026-12-05T18:32:02Z", "cache_read_input_tokens": 8661785, "input_tokens": 252, "cache_creation_input_tokens": 259842, "output_tokens": 58505}
