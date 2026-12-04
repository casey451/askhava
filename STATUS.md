# Ask Hava build status

Updated 2026-12-04T03:06:20Z by runner 1ce61fd419e5 (actions).

**Building: T859 in progress since 02:58Z; 775 of 925 done; week 2% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 775 of 925 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T859 claimed 02:58Z, lease until 06:04Z
- **Week:** 2% used, 189.0M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 03:05Z, 0 min before this update
- **Keeper:** last ran 03:02Z, next wake 05:59Z

## Needs attention
- BLOCKED T899: plan gap reported: PLAN GAP: outside ownership: tests/integration/tests/web_last_question.rs
T874's test asserts a stop on an already-closed request answers None (lines 583, 1066, 1140) and a choice fault case at 650. T899 acceptance (D-6047 B) requires Some plus sender-wide purge/cancel, and allows only TD-INT-20's second-call assertion to change. cargo test -p askhava-integration --test web_last_question: 19 passed, 4 failed (direct_reask_and_stop_early_returns, page_stop_refuses_unknown_and_closed_requests, stop_read_faults_are_atomic, text_stop_refuses_unknown_and_closed_requests). Confirmed by reviewer agen; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T899 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T899 (since 2026-12-04T03:05:03Z, no attempt used; a plan change fixes it): outside ownership: tests/integration/tests/web_last_question.rs
- Strict plan check red: 21 problem(s) on tasks still to run (+396 on DONE tasks); first: T704: stored context_pct 33% but it measures 38%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 1 | 7 min | 03:05Z | PLAN GAP: outside ownership: tests/integration/tests/web_last_question.rs / T874's test asserts a stop on an already-clo |
| T858 | intake: the web request answers the remaining question steps | done | 1 | 91 min | 02:12Z |  |
| T874 | intake: a page variant of the last question (first name and  | done | 3 | 2 h 32 min | 23:12Z | Budget stop. Reviewer finding: app/intake/src/conversation.rs coverage below 84.0 floor (generic stop_with and ask_name_ |
| T995 | server tests: TD-PRIV-21's masking check counts `0199` only  | done | 1 | 39 min | 21:30Z |  |
| T874 | intake: a page variant of the last question (first name and  | BLOCKED | 2 | 4 h 14 min | 14:54Z |  |
| T874 | intake: a page variant of the last question (first name and  | check_failed | 1 | 64 min | 09:12Z |  |
| T966 | Sentinel Rust router panic, log/Sentry and AI transport proo | done | 2 | 75 min | 08:34Z | Reviewer 2 (head b96bd52c36980bcf2de7e2b2425d654c391cc1fc) FINDINGS: app/server/tests/sentinel.rs:198-206 passes sentry_ |
| T897 | runner (harness): rule (b) proves a worker's quiet commit fr | done | 1 | 74 min | 07:45Z |  |
| T896 | payments: the payment timer re-checks its due time, the paus | done | 1 | 67 min | 07:38Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | done | 5 | 49 min | 07:19Z | Reviewer after the findings round (head d71765991e4223d24b055c7f97183e4f756eb347) still found: phone_shaped (app/privacy |
| T966 | Sentinel Rust router panic, log/Sentry and AI transport proo | QUEUED | 1 | 41 min | 07:14Z |  |
| T749 | messaging: the unused `business_pick_waiting` text template  | QUEUED | 2 | 46 min | 06:20Z | runner smoke red on 4a9ce9b82ef5 (bash scripts/smoke.sh, D-3530): / running 13 tests / test td_pick_36_the_code_page_doe |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 4 | 4 min | 05:31Z | PLAN GAP: app/picks/src/handlers.rs:107-110 and app/picks/src/reminder_run.rs:189-191: the original pick email (template |
| T870 | server and portals: her data download includes the conversat | done | 1 | 64 min | 04:30Z |  |
| T964 | Harness: conditional post-intent Confirm fault | done | 1 | 54 min | 03:36Z |  |
| T963 | Site: suspension banner status role | done | 1 | 49 min | 03:30Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 1 | 3 min | 03:15Z | PLAN GAP: app/picks/src/handlers.rs:109 and app/messaging/templates/en.json:352 — the original pick email has no Confirm |

### Plan and harness merges on main
- 18:32Z Harness: re-point the stale sole-word CANCEL mutant after T873 (D-6523) (#1758)

## Progress (requirements verified)

**Requirements verified:** 436 of 736 (59.2%) · partial 291 · unstarted 9
**Tasks merged (throughput only):** 775 of 925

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
| security | 22 | 30 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 29 | 3 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-04T02:28:00Z (week)): week: 5.0M used, 189.0M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-19T05:57:13Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 418 of 461 done
- stage 6: 0 of 112 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T859 (lease until 2026-12-04T06:04:24Z)

## Last usage reading
- {"task": "T899", "at": "2026-12-04T03:05:03Z", "cache_creation_input_tokens": 128399, "input_tokens": 78, "output_tokens": 21566, "cache_read_input_tokens": 2301883}
