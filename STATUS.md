# Ask Hava build status

Updated 2026-12-07T20:24:25Z by runner 7429b5f5fa44 (actions).

**Idle since 20:21Z; 813 of 955 done; week 32% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 813 of 955 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 20:21Z (no task in progress)
- **Week:** 32% used, 126.9M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 20:23Z, 0 min before this update
- **Keeper:** last ran 20:15Z, next wake 22:54Z

## Needs attention
- BLOCKED T222: over budget: T222: J1 full journey (text to day-3 DONE) and its closing checks now pass on served paths with no seeded pick, charge or authorization (head 959112f91d). Remaining: eslint on the three owned files, keyboard-driver run, check_code_docs, docs/decisions.md entry D-5641 (findings: no homeowner text delivered in harness so M03 delivery order narrows to T961; trailing comma in stored name at app/intake/src/rules.rs:420; two identical card_authorization rows after first paid Confirm; charge_receipt queued time follows real clock; day-3 unreachable_no_talked email despite 50s masked call, check again; split the task or fix the plan, then run `python3 -m runner --requeue T222 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T851: over budget: J2 paid journey passes end to end (sign-up through charge, statement CSV, paid closers). The separate "Can't take it" decline journey never passed: last commit 7429b5f5fa signs the business in via emailed link and code before pressing "Can't take it", untested. No-charge closer never ran. Left: run spec until decline journey and closer pass, full run without --no-deps, prehandin.sh and --ally. Run time about 15 min; timeout raised to 25 min. Note: one Confirm press with save-card writes two identical payments.card_authorization rows (not owned by T851). HOLD/Away/BUSY stay with T960.; split the task or fix the plan, then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 12 problem(s) on tasks still to run (+47 on DONE tasks); first: T533: stored context_pct 8% but it measures 15%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 4 | 88 min | 20:21Z | J2 paid journey passes end to end (sign-up through charge, statement CSV, paid closers). The separate "Can't take it" de |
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
| T863 | portals and site: the pick code goes by email when texting i | QUEUED | 2 | 102 min | 21:41Z |  |
| T567 | Confirm press records the FEE-015 authorization for a busine | done | 2 | 100 min | 21:23Z | PLAN GAP: outside ownership: tests/e2e/j3.ts / Reviewer-confirmed (head b46b46749d4f59ce95b210ddc8c2c339be112eb9): J3 st |
| T901 | intake (harness): a web chat session that states an age unde | QUEUED | 2 | 89 min | 21:08Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 456 of 736 (62.0%) · partial 272 · unstarted 8
**Tasks merged (throughput only):** 813 of 954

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
- Pacing (session_reading 2026-12-07T18:42:25Z (week)): week: 67.1M used, 126.9M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-23T06:58:12Z.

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
- nothing

## Last usage reading
- {"task": "T851", "at": "2026-12-07T20:21:53Z", "cache_creation_input_tokens": 165487, "input_tokens": 233, "output_tokens": 46936, "cache_read_input_tokens": 14427411}
