# Ask Hava build status

Updated 2026-12-07T23:34:39Z by runner 29bfd3826ca2 (manual).

**Building: T548 in progress since 22:41Z; 814 of 955 done; week 34% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 814 of 955 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 3: T548 claimed 22:41Z, lease until 02:13Z
- **Week:** 34% used, 125.1M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 23:27Z, 7 min before this update
- **Keeper:** last ran 23:26Z, next wake 02:15Z

## Needs attention
- CLAIMS STOPPED: nightly success on 29bfd3826ca2, failures_since_green 0; no stage passed its exit test
- BLOCKED T222: Ci: failure; E2e: failure
E2e failed at step: The journeys (npx playwright test tests/e2e)
{"timestamp":"2026-12-07T22:45:29.167435Z","level":"INFO","message":"task run","task":2963,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T22:45:29.167620Z","level":"INFO","message":"task run","task":2964,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T22:45:29.171429Z","level":"INFO","message":"task run","task":2965,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T22:45:29.172391Z","level":"INFO","message":"task run","task":2966,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T22:45:29.173602Z","level":"INFO","message":"task run","task":2968,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T22:45:29.174452Z","level":"INFO","message":"task run","task":2967,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
  ✘  280 [late] › tests/e2e/j1_full.spec.ts:9:1 › J1 full SMS journey INT-043 through JOB-017 (1.6m)
##[error]  1) [late] › tests/e2e/j1_full.spec.ts:9:1 › J1 full SMS journey INT-043 through JOB-017 › PICK-053 TXT-016 WORD-005 real ordered quotes 
Ci failed at step: All five jobs passed
##[error]Process completed with exit code 1.
- BLOCKED T851: plan gap reported: PLAN GAP: tests/a11y/page_states.ts:684-685 and app/picks/src/open_cards_run.rs:178 (owned by picks). The /owner/health page state inserts a quotes.job_card whose business_id does not exist (gen_random_uuid, no FK); site_speed.spec.ts (e2e main project) uses it before j2_full (late project). open_cards_run.rs:129 lists that business and :178 business() returns UnknownBusiness, failing the whole hourly open-cards run, so no 5 p.m. email is queued for the journey business (CARD-022); j2_full.ts:442 quoteFromDigest times out in a full run (279 passed, 1 failed). Intermittent: only if the bad id s; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 7 problem(s) on tasks still to run (+48 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 6 | 49 min | 23:13Z | PLAN GAP: tests/a11y/page_states.ts:684-685 and app/picks/src/open_cards_run.rs:178 (owned by picks). The /owner/health  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | check_failed | 8 | 85 min | 22:20Z | T222: J1 full journey (text to day-3 DONE) and its closing checks now pass on served paths with no seeded pick, charge o |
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
| T630 | A web-chat emergency while the homeowner line is paused rais | done | 1 | 116 min | 02:25Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | QUEUED | 1 | 57 min | 02:25Z |  |
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 4 | 117 min | 02:16Z |  |
| T901 | intake (harness): a web chat session that states an age unde | done | 4 | 66 min | 00:43Z | Reviewer 2 (head bb32c016bd34df15c92b303a7d1df1b13df3b843) FINDINGS: privacy, INT-038/PRIV-007. After a 13-17 stop on a  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 728 · unstarted 8
**Tasks merged (throughput only):** 814 of 955

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 0 | 35 |
| ai | 0 | 26 | 3 | 29 |
| businesses | 0 | 57 | 1 | 58 |
| calls | 0 | 25 | 0 | 25 |
| consent | 0 | 35 | 0 | 35 |
| fees | 0 | 52 | 0 | 52 |
| intake | 0 | 44 | 0 | 44 |
| job-cards | 0 | 24 | 0 | 24 |
| licensing | 0 | 48 | 0 | 48 |
| lifecycle | 0 | 28 | 0 | 28 |
| messaging | 0 | 45 | 0 | 45 |
| ops-recovery | 0 | 53 | 1 | 54 |
| privacy | 0 | 31 | 0 | 31 |
| quiet-hours | 0 | 9 | 0 | 9 |
| quotes-pick | 0 | 56 | 0 | 56 |
| recurring | 0 | 11 | 0 | 11 |
| security | 0 | 52 | 3 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-07T22:31:41Z (week)): week: 68.9M used, 125.1M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-23T12:16:15Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 457 of 476 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 3: T548 (lease until 2026-12-08T02:13:20Z)

## Last usage reading
- {"task": "T851", "at": "2026-12-07T23:13:38Z", "input_tokens": 243, "output_tokens": 44688, "cache_read_input_tokens": 9094043, "cache_creation_input_tokens": 145289}
