# Ask Hava build status

Updated 2026-12-08T23:38:45Z by runner 8b854cf94058 (actions).

**Building: T637 in progress since 23:35Z; 824 of 966 done; week 51% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 824 of 966 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 2: T637 claimed 23:35Z, lease until 02:35Z
- **Week:** 51% used, 89.5M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 23:37Z, 0 min before this update
- **Keeper:** last ran 23:02Z, next wake 23:22Z

## Needs attention
- BLOCKED T970: plan gap reported: PLAN GAP: outside ownership: tests/e2e/j3.ts:134-468 (J3 has no served masked-call step; kit/prompts/T970.md:11 stop condition). Evidence: grep -ciE 'mask|voice|/webhooks/twilio/voice|call_relay' tests/e2e/j3.ts tests/e2e/j3_operator.spec.ts gives 0 and 0; docs/test-design.md:97-103 J3 steps 1-6 have no masked call; the reviewer confirmed it.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T970 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T970 (since 2026-12-08T23:37:03Z, no attempt used; a plan change fixes it): outside ownership: tests/e2e/j3.ts:134-468 (J3 has no served masked-call step; kit/prompts/T970.md:11 stop condition). Evidence: grep -ciE 'mask|voice|/webhooks/twilio/voice|call_relay' tests/e2e/j3.ts tests/e2e/j3_operator.spec.ts gives 0 and 0; docs/test-design.md:97-103 J3 steps 1-6 have no masked call; the reviewer confirmed it.
- PLAN GAP T694 (since 2026-12-08T22:33:54Z, no attempt used; a plan change fixes it): T694: prompt kit/prompts/T694.md is missing; run scripts/gen_prompts.py; T694: branch claude/task/T694-plan-health is named by its requirements, tests or reads, but neither it nor a dependency owns it and it does not exist yet
- Strict plan check red: 10 problem(s) on tasks still to run (+54 on DONE tasks); first: T598: stored context_pct 15% but it measures 23%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T970 | Sentinel journey seams and strict checkpoint inventory | BLOCKED | 1 | 5 min | 23:37Z | PLAN GAP: outside ownership: tests/e2e/j3.ts:134-468 (J3 has no served masked-call step; kit/prompts/T970.md:11 stop con |
| T532 | Journeys J1 and J2 full variants, keyboard-only | BLOCKED | 2 | 84 min | 21:17Z | Reviewer 2 on head b21c5500a58061cb2445c85428d49546b4a289b1: REVIEW-VERDICT: FINDINGS. Finding (1) J2-after-J1 is fixed  |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | check_failed | 4 | 89 min | 21:17Z | Budget stop. Worker committed 17143af9fe (spec seeds, timeouts, D-6895). Local run: LIC-019 passed; TXT-035/036, PICK-03 |
| T967 | Sentinel primitives: detectors, controls, log capture and fi | done | 2 | 59 min | 20:23Z | Reviewer 2 (head 57689585fb77b04f3c03449144c2ce4336804bd6) still FINDINGS after the fix round. Both round-1 findings fix |
| T533 | Journeys J1 and J2 in web-and-email mode (TD-TXT-15's J1 and | BLOCKED | 2 | 32 min | 19:37Z | PLAN GAP: outside ownership: tests/e2e/j1_full.ts, tests/e2e/j2_full.ts. j2_full.ts:533 PICKED requires the /webhooks/tw |
| T532 | Journeys J1 and J2 full variants, keyboard-only | QUEUED | 1 | 24 min | 19:31Z |  |
| T967 | Sentinel primitives: detectors, controls, log capture and fi | QUEUED | 1 | 56 min | 19:10Z |  |
| T533 | Journeys J1 and J2 in web-and-email mode (TD-TXT-15's J1 and | QUEUED | 1 | 15 min | 18:47Z |  |
| T965 | Browser-tamper test, part 3: the remaining TD-SEC-14 cells a | done | 2 | 65 min | 18:11Z | Budget stop with reviewer FINDINGS on head 9fb1c8fd4b7d145043c5bc8a492a50d157b180ab. / 1. tests/integration/tests/browse |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | done | 14 | 47 min | 17:22Z | STUCK: j1_full still fails at step 6 ("We can't place the call right now. Calls stop at night and after a daily limit.") |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | BLOCKED | 3 | 27 min | 17:07Z |  |
| T965 | Browser-tamper test, part 3: the remaining TD-SEC-14 cells a | BLOCKED | 1 | 33 min | 15:38Z |  |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | check_failed | 2 | 57 min | 15:26Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 13 | 40 min | 15:05Z |  |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | QUEUED | 1 | 22 min | 14:13Z |  |
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | done | 6 | 62 min | 13:45Z | T633 attempt 5 added 14 browser-tamper tests for the link, homeowner and complaint routes (browser_tamper 58/58, clippy  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 12 | 36 min | 13:14Z |  |
| T633 | Browser-tamper test, part 2: link-token, homeowner and compl | BLOCKED | 5 | 38 min | 11:33Z |  |
| T413 | J4 waits for its own call-back before checking the digest, a | done | 3 | 47 min | 11:33Z | Reviewer 2 on head f425878c5e349253f115331f02eb585354f893a0: FINDINGS. tests/e2e/journey_proof.ts:85-107,150-153: a 7-di |
| T851 | Journey J2 full core: business sign-up through charge and st | done | 9 | 72 min | 11:27Z | T851 attempt 7: open-cards run skips unknown business (D-6850) with test; five j2_full full-run fixes committed (D-6486) |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 11 | 22 min | 10:30Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 463 of 736 (62.9%) · partial 266 · unstarted 7
**Tasks merged (throughput only):** 824 of 966

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 28 | 7 | 0 | 35 |
| ai | 12 | 14 | 3 | 29 |
| businesses | 39 | 18 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 26 | 9 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 24 | 20 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 26 | 2 | 0 | 28 |
| messaging | 28 | 17 | 0 | 45 |
| ops-recovery | 29 | 24 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 28 | 28 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 29 | 2 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-08T23:01:45Z (week)): week: 104.5M used, 89.5M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-24T15:44:50Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 467 of 487 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T637 (lease until 2026-12-09T02:35:01Z)

## Last usage reading
- {"task": "T970", "at": "2026-12-08T23:37:03Z", "input_tokens": 42, "cache_creation_input_tokens": 103294, "cache_read_input_tokens": 1071145, "output_tokens": 8727}
