# Ask Hava build status

Updated 2026-12-08T11:35:51Z by runner 0af04b684fa9 (actions).

**Idle since 11:33Z; 818 of 961 done; week 42% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 818 of 961 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 11:33Z (no task in progress)
- **Week:** 42% used, 108.7M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 11:35Z, 0 min before this update
- **Keeper:** last ran 11:29Z, next wake 13:58Z

## Needs attention
- BLOCKED T222: review_missing on a070d66ef040 (D-3728): not proven reviewed or worker-made
(a) a070d66ef040 T222 review: D-5641 records the fixture business phones and j4's number range (D-6799): no --reviewer-agent transcript on claude-opus-5-5 ends in `REVIEW-VERDICT: APPROVED a070d66ef0401008c1bdb59406ab6ad5041ab52a` with its own `git rev-parse HEAD` result
(b) a070d66ef040 T222 review: D-5641 records the fixture business phones and j4's number range (D-6799): no --worker-agent transcript holds Git's `[claude/task/T222-journeys-full-variants <abbrev>]` line for it
- BLOCKED T633: over budget: T633 attempt 5 added 14 browser-tamper tests for the link, homeowner and complaint routes (browser_tamper 58/58, clippy -p askhava-integration clean, prehandin and prehandin --ally green). Commits ecc1d6a8f1, 039641de38, 6ff3dbf0fc, 7e1bcfa933, 0af04b684f. The SEC-033 sentinel scan of pages, scripts, source maps and logged URLs is still not built, nor review fixes 1 and 4 that belong to it. No new reviewer has read this head. Ci builds no .js, so served scripts can only be scanned from the .ts sources or a temporary static folder. /c/{token}/{answer}, /f/{token}, /q/{token}/updates are left to; split the task or fix the plan, then run `python3 -m runner --requeue T633 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 10 problem(s) on tasks still to run (+49 on DONE tasks); first: T633: stored context_pct 17% but it measures 22%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | BLOCKED | 5 | 38 min | 11:33Z | T633 attempt 5 added 14 browser-tamper tests for the link, homeowner and complaint routes (browser_tamper 58/58, clippy  |
| T413 | J4 waits for its own call-back before checking the digest, a | MERGE_PENDING | 3 | 47 min | 11:33Z | Reviewer 2 on head f425878c5e349253f115331f02eb585354f893a0: FINDINGS. tests/e2e/journey_proof.ts:85-107,150-153: a 7-di |
| T851 | Journey J2 full core: business sign-up through charge and st | MERGE_PENDING | 9 | 72 min | 11:27Z | T851 attempt 7: open-cards run skips unknown business (D-6850) with test; five j2_full full-run fixes committed (D-6486) |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 11 | 22 min | 10:30Z | STUCK: j1_full still fails at step 6 ("We can't place the call right now. Calls stop at night and after a daily limit.") |
| T560 | The pick code step never puts the typed code back in the pag | done | 1 | 64 min | 10:11Z |  |
| T413 | J4 waits for its own call-back before checking the digest, a | QUEUED | 2 | 38 min | 09:58Z |  |
| T974 | The runner's WIP guard matches tamper only as a whole word,  | done | 1 | 45 min | 09:53Z |  |
| T413 | J4 waits for its own call-back before checking the digest, a | QUEUED | 1 | 52 min | 09:10Z |  |
| T973 | Each late e2e journey runs on its own database and clock in  | done | 3 | 49 min | 07:59Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T973 | Each late e2e journey runs on its own database and clock in  | check_failed | 2 | 49 min | 06:17Z |  |
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | BLOCKED | 4 | 35 min | 04:57Z |  |
| T973 | Each late e2e journey runs on its own database and clock in  | check_failed | 1 | 46 min | 04:46Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 8 | 42 min | 03:35Z |  |
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | BLOCKED | 3 | 37 min | 03:29Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 10 | 44 min | 02:38Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 460 of 736 (62.5%) · partial 269 · unstarted 7
**Tasks merged (throughput only):** 818 of 961

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 28 | 7 | 0 | 35 |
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
- Pacing (session_reading 2026-12-08T10:33:35Z (week)): week: 85.3M used, 108.7M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-24T02:14:37Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 461 of 482 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T633", "at": "2026-12-08T11:33:13Z", "cache_creation_input_tokens": 169073, "output_tokens": 55357, "input_tokens": 226, "cache_read_input_tokens": 14005425}
