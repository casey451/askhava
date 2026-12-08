# Ask Hava build status

Updated 2026-12-08T22:11:13Z by runner 944de3d6c5a9 (actions).

**Idle since 21:17Z; 824 of 962 done; week 50% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 824 of 962 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 21:17Z (no task in progress)
- **Week:** 50% used, 94.9M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 21:56Z, 14 min before this update
- **Keeper:** last ran 21:22Z, next wake 21:42Z

## Needs attention
- BLOCKED T533: plan gap reported: PLAN GAP: outside ownership: tests/e2e/j1_full.ts, tests/e2e/j2_full.ts. j2_full.ts:533 PICKED requires the /webhooks/twilio/sms route in captureStage (j2.pay :265), which web-and-email J2 never posts; j1_full.ts:715 webMarker needs private proofState trace (:91-100) only postForm sends, so j1.pay capturePreRelease fails on the web channel. Smallest plan change: j1_full.ts exports its trace or accepts a web marker; j2_full.ts captureStage accepts the keyed-web activity marker. Reviewer confirmed (head d13e1899ac7364da56046cb84d875c929aabbddf). Also unresolved: axe incomplete at 320px on /reque; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T533 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T532: over budget: Reviewer 2 on head b21c5500a58061cb2445c85428d49546b4a289b1: REVIEW-VERDICT: FINDINGS. Finding (1) J2-after-J1 is fixed by reading (rocCheckedNow records an Active check at the app clock); not run by the reviewer. Remaining:
1. tests/a11y/j_full_keyboard.spec.ts:204-205 and :212-216: drop the agency_record insert (J1's importRoc already imports ROC100001, tests/fixtures/license_source/roc line 2; j2_full.ts:349 would fail first otherwise), or show it is needed. Remove from the doc comment the false claim "J1's newer list also lacks ROC100001, which j2.ts storeRocList adds only when no list exi; split the task or fix the plan, then run `python3 -m runner --requeue T532 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T853: Ci: failure; E2e: cancelled
E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_late.sh, D-6860)
NOTICE:  database "askhava_ci_late_1" does not exist, skipping
late 1: j1_full.spec.ts exit 0 in 91s
passed 1
NOTICE:  database "askhava_ci_late_2" does not exist, skipping
late 2: j1_homeowner.spec.ts exit 0 in 12s
passed 11
NOTICE:  database "askhava_ci_late_3" does not exist, skipping
late 3: j2_full.spec.ts exit 0 in 448s
passed 1
NOTICE:  database "askhava_ci_late_4" does not exist, skipping
Ci failed at step: All five jobs passed
Checks: success, Lint and slow tests: success, Python: success, Coverage: success, E2e: cancelled
##[error]Process completed with exit code 1.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T533 (since 2026-12-08T19:37:38Z, no attempt used; a plan change fixes it): outside ownership: tests/e2e/j1_full.ts, tests/e2e/j2_full.ts. j2_full.ts:533 PICKED requires the /webhooks/twilio/sms route in captureStage (j2.pay :265), which web-and-email J2 never posts; j1_full.ts:715 webMarker needs private proofState trace (:91-100) only postForm sends, so j1.pay capturePreRelease fails on the web channel. Smallest plan change: j1_full.ts exports its trace or accepts a web marker; j2_full.ts captureStage accepts the keyed-web activity marker. Reviewer confirmed (head d13e1899ac7364da56046cb84d875c929aabbddf). Also unresolved: axe incomplete at 320px on /request, and request sent before SEND after email-updates answer (unconfirmed whether app or spec is wrong).
- Strict plan check red: 14 problem(s) on tasks still to run (+54 on DONE tasks); first: T533: stored context_pct 8% but it measures 23%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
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
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 6 | 49 min | 23:13Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | check_failed | 8 | 85 min | 22:20Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | done | 9 | 67 min | 22:14Z | Budget stop after worker. Head 725c88661d on claude/task/T119-e2e-j4-outage. Commits: 3573aeb8ac (a6 WIP diff applied, D |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 467 of 736 (63.5%) · partial 262 · unstarted 7
**Tasks merged (throughput only):** 824 of 962

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 30 | 5 | 0 | 35 |
| ai | 12 | 14 | 3 | 29 |
| businesses | 39 | 18 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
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
- Pacing (session_reading 2026-12-08T19:40:26Z (week)): week: 99.1M used, 94.9M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-24T12:52:44Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 467 of 483 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T532", "at": "2026-12-08T21:17:34Z", "cache_creation_input_tokens": 266592, "cache_read_input_tokens": 9421007, "input_tokens": 306, "output_tokens": 69446}
