# Ask Hava build status

Updated 2026-12-08T03:37:41Z by runner e6b4a7a7cb73 (actions).

**Idle since 03:35Z; 815 of 956 done; week 37% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 815 of 956 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 03:35Z (no task in progress)
- **Week:** 37% used, 121.2M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 03:32Z, 5 min before this update
- **Keeper:** last ran 03:31Z, next wake 06:30Z

## Needs attention
- BLOCKED T222: session ended without handing in
- BLOCKED T851: session ended without handing in
- BLOCKED T633: Reviewer 2 at head 1ffd8d5ab18891951a740ded7ece702079e8b125: three earlier findings fixed. Remaining:
1. SEC-033 phone check misses formatted phones (browser_tamper.rs, sentinels, ~line 1955): only +19285550181 and 9285550181 are checked; app formats phones as (928) 555-0100 (app/site/src/pages.rs:839, WEB-017). Fix: also check 555-0181 or the (928) 555-0181 and 928-555-0181 forms for each phone, and add a case to sec_033_leak_finds_every_copy_outside_its_readback.
2. refuses_request (~lines 1096-1105): zero-event and raw-path log checks pass on an empty capture. Fix: first assert the capture holds at least one line for this request (positive control).
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 13 problem(s) on tasks still to run (+49 on DONE tasks); first: T533: stored context_pct 8% but it measures 15%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 8 | 42 min | 03:35Z | T851 attempt 7: open-cards run skips unknown business (D-6850) with test; five j2_full full-run fixes committed (D-6486) |
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | BLOCKED | 3 | 37 min | 03:29Z | session ended without handing in |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 10 | 44 min | 02:38Z | STUCK: j1_full still fails at step 6 ("We can't place the call right now. Calls stop at night and after a daily limit.") |
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | QUEUED | 2 | 15 min | 02:38Z |  |
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | BLOCKED | 1 | 33 min | 01:41Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 7 | 80 min | 01:22Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 9 | 48 min | 00:43Z |  |
| T548 | Browser-tamper test: a changed fee, amount or ID in a form o | done | 1 | 69 min | 23:50Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 6 | 49 min | 23:13Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | check_failed | 8 | 85 min | 22:20Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | done | 9 | 67 min | 22:14Z | Budget stop after worker. Head 725c88661d on claude/task/T119-e2e-j4-outage. Commits: 3573aeb8ac (a6 WIP diff applied, D |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 5 | 31 min | 21:43Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 4 | 88 min | 20:21Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 7 | 74 min | 20:06Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 8 | 13 min | 19:59Z |  |
| T568 | A quote-page pick sends the homeowner the PICK-045 Done text | done | 3 | 94 min | 17:30Z | runner smoke red on 3ba00c15376d: askhava-integration architecture_migrations td_sec_10_migrations_and_sql_obey_the_rule |
| T906 | intake: the age stop's job cancel retries after a lost race, | done | 2 | 89 min | 17:23Z | runner smoke red on 5883b55f9eb3 (bash scripts/smoke.sh, D-3530): / test ended_during_create_refunds_late_success_exactl |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 7 | 76 min | 17:19Z |  |
| T906 | intake: the age stop's job cancel retries after a lost race, | QUEUED | 1 | 90 min | 15:45Z |  |
| T568 | A quote-page pick sends the homeowner the PICK-045 Done text | BLOCKED | 2 | 79 min | 13:40Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | done | 6 | 68 min | 12:33Z | PLAN GAP: app/server/tests/name_address_answer.rs:80 (and :464 to :470): D-6818's closed address rule (docs/decisions.md |
| T863 | portals and site: the pick code goes by email when texting i | done | 7 | 63 min | 11:30Z | Budget stop after fix round. Head 68400b6afc fixes reviewer finding (route_off_text reads address before per-IP check; C |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 6 | 55 min | 11:25Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | BLOCKED | 5 | 6 min | 10:38Z |  |
| T863 | portals and site: the pick code goes by email when texting i | check_failed | 6 | 83 min | 08:39Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | BLOCKED | 4 | 44 min | 08:05Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | check_failed | 5 | 90 min | 07:54Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | BLOCKED | 3 | 64 min | 05:43Z |  |
| T863 | portals and site: the pick code goes by email when texting i | check_failed | 5 | 83 min | 05:19Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 4 | 52 min | 04:27Z |  |
| T579 | The pick notice carries the business's text recipients, as t | done | 1 | 58 min | 04:11Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | QUEUED | 2 | 39 min | 03:44Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 461 of 736 (62.6%) · partial 268 · unstarted 7
**Tasks merged (throughput only):** 815 of 956

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 12 | 14 | 3 | 29 |
| businesses | 36 | 21 | 1 | 58 |
| calls | 17 | 8 | 0 | 25 |
| consent | 27 | 8 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 23 | 21 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 28 | 17 | 0 | 45 |
| ops-recovery | 29 | 24 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 29 | 27 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 29 | 2 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-08T01:56:04Z (week)): week: 72.8M used, 121.2M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-23T18:33:05Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 458 of 477 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T633", "at": "2026-12-08T03:29:18Z", "cache_creation_input_tokens": 331032, "output_tokens": 80560, "cache_read_input_tokens": 12886113, "input_tokens": 269}
