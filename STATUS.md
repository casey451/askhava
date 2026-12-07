# Ask Hava build status

Updated 2026-12-07T21:54:28Z by runner 4fc6d2a28eb4 (actions).

**Building: T222 in progress since 20:55Z; 813 of 955 done; week 33% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 813 of 955 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T222 claimed 20:55Z, lease until 00:54Z; lane 3: T119 claimed 21:06Z, lease until 00:36Z
- **Week:** 33% used, 127.0M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 21:54Z, 0 min before this update
- **Keeper:** last ran 21:46Z, next wake 00:39Z

## Needs attention
- BLOCKED T851: plan gap reported: PLAN GAP: outside ownership: app/server/src/cant_take_route.rs, app/server/src/lib.rs. cant_take_route.rs:67-68 routes(pool) hard-codes SystemClock; after the e2e clock advance (needed for CARD-022) the Can't take press writes ended_at earlier than picked_at and picks.pick_check1 (migrations/0079_picks_code.sql:32) refuses it (route answers failed). Fix: cant_take_route::routes_at(pool, clock) like action_links::routes_at (app/server/src/action_links.rs:196), lib.rs:605 passes site.clock; log decision (lib.rs:816-818 says business portal stays real clock). Reviewer confirmed. Also business sig; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T851 (since 2026-12-07T21:43:47Z, no attempt used; a plan change fixes it): outside ownership: app/server/src/cant_take_route.rs, app/server/src/lib.rs. cant_take_route.rs:67-68 routes(pool) hard-codes SystemClock; after the e2e clock advance (needed for CARD-022) the Can't take press writes ended_at earlier than picked_at and picks.pick_check1 (migrations/0079_picks_code.sql:32) refuses it (route answers failed). Fix: cant_take_route::routes_at(pool, clock) like action_links::routes_at (app/server/src/action_links.rs:196), lib.rs:605 passes site.clock; log decision (lib.rs:816-818 says business portal stays real clock). Reviewer confirmed. Also business sign-in link cap (models.rs:97 links_since, real time) is plausibly hit by advanced-clock action links. Paid J2 passes; decline journey, no-charge closer, full run, prehandin and --ally not done. Worker's uncommitted j2_full.ts decline() edit (Confirm review step's Can't take it link) is not committed.
- Strict plan check red: 13 problem(s) on tasks still to run (+47 on DONE tasks); first: T222: stored context_pct 17% but it measures 27%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 5 | 31 min | 21:43Z | PLAN GAP: outside ownership: app/server/src/cant_take_route.rs, app/server/src/lib.rs. cant_take_route.rs:67-68 routes(p |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 4 | 88 min | 20:21Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 7 | 74 min | 20:06Z | T222: J1 full journey (text to day-3 DONE) and its closing checks now pass on served paths with no seeded pick, charge o |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 8 | 13 min | 19:59Z | Budget stop after worker. Head 725c88661d on claude/task/T119-e2e-j4-outage. Commits: 3573aeb8ac (a6 WIP diff applied, D |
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
| T630 | A web-chat emergency while the homeowner line is paused rais | done | 1 | 116 min | 02:25Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | QUEUED | 1 | 57 min | 02:25Z |  |
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 4 | 117 min | 02:16Z |  |
| T901 | intake (harness): a web chat session that states an age unde | done | 4 | 66 min | 00:43Z | Reviewer 2 (head bb32c016bd34df15c92b303a7d1df1b13df3b843) FINDINGS: privacy, INT-038/PRIV-007. After a 13-17 stop on a  |
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 3 | 59 min | 22:50Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 3 | 36 min | 22:50Z |  |
| T901 | intake (harness): a web chat session that states an age unde | BLOCKED | 3 | 42 min | 22:04Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 456 of 736 (62.0%) · partial 272 · unstarted 8
**Tasks merged (throughput only):** 813 of 955

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 12 | 14 | 3 | 29 |
| businesses | 35 | 22 | 1 | 58 |
| calls | 17 | 8 | 0 | 25 |
| consent | 27 | 8 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 20 | 24 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 28 | 17 | 0 | 45 |
| ops-recovery | 29 | 24 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 28 | 28 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 28 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-07T20:23:50Z (week)): week: 67.0M used, 127.0M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-23T08:28:21Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 456 of 476 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T222 (lease until 2026-12-08T00:54:28Z)
- lane 3: T119 (lease until 2026-12-08T00:36:57Z)

## Last usage reading
- {"task": "T851", "at": "2026-12-07T21:43:47Z", "cache_read_input_tokens": 6650552, "input_tokens": 191, "cache_creation_input_tokens": 150587, "output_tokens": 30086}
