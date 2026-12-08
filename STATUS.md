# Ask Hava build status

Updated 2026-12-08T19:28:42Z by runner 93b0614b32be (actions).

**Building: T533 in progress since 19:04Z; 823 of 961 done; week 48% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 823 of 961 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T533 claimed 19:04Z, lease until 22:07Z; lane 2: T967 claimed 19:24Z, lease until 22:24Z; lane 3: T532 claimed 19:06Z, lease until 22:28Z
- **Week:** 48% used, 96.0M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 19:26Z, 2 min before this update
- **Keeper:** last ran 19:14Z, next wake 19:34Z

## Needs attention
- BLOCKED T853: over budget: Budget stop. Worker committed 17143af9fe (spec seeds, timeouts, D-6895). Local run: LIC-019 passed; TXT-035/036, PICK-037, PICK-046 failed before the fixes; FEE-012 and FEE-010 not seen; fixes never re-run. Port 4010 held by leftover stand-ins; free it, then run bash scripts/e2e_late.sh tests/e2e/j2_full_variants.spec.ts, then both prehandin scripts.; split the task or fix the plan, then run `python3 -m runner --requeue T853 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 15 problem(s) on tasks still to run (+53 on DONE tasks); first: T533: stored context_pct 8% but it measures 23%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T967 | Sentinel primitives: detectors, controls, log capture and fi | QUEUED | 1 | 56 min | 19:10Z | Reviewer 2 (head 57689585fb77b04f3c03449144c2ce4336804bd6) still FINDINGS after the fix round. Both round-1 findings fix |
| T533 | Journeys J1 and J2 in web-and-email mode (TD-TXT-15's J1 and | QUEUED | 1 | 15 min | 18:47Z | Reviewer 2 (head 3e985656b681e22fc04cbad769e1744629d47a7f) FINDINGS: / 1. tests/e2e/j1_j2_web_email.spec.ts:262 and :76: |
| T965 | Browser-tamper test, part 3: the remaining TD-SEC-14 cells a | done | 2 | 65 min | 18:11Z | Budget stop with reviewer FINDINGS on head 9fb1c8fd4b7d145043c5bc8a492a50d157b180ab. / 1. tests/integration/tests/browse |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | done | 14 | 47 min | 17:22Z | STUCK: j1_full still fails at step 6 ("We can't place the call right now. Calls stop at night and after a daily limit.") |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | BLOCKED | 3 | 27 min | 17:07Z | Budget stop. Worker committed 17143af9fe (spec seeds, timeouts, D-6895). Local run: LIC-019 passed; TXT-035/036, PICK-03 |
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
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 5 | 31 min | 21:43Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 4 | 88 min | 20:21Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 7 | 74 min | 20:06Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 8 | 13 min | 19:59Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 466 of 736 (63.3%) · partial 263 · unstarted 7
**Tasks merged (throughput only):** 823 of 961

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 12 | 14 | 3 | 29 |
| businesses | 38 | 19 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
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
- Pacing (session_reading 2026-12-08T19:13:06Z (week)): week: 98.0M used, 96.0M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-24T11:30:26Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 466 of 482 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T533 (lease until 2026-12-08T22:07:54Z)
- lane 2: T967 (lease until 2026-12-08T22:24:40Z)
- lane 3: T532 (lease until 2026-12-08T22:28:41Z)

## Last usage reading
- {"task": "T967", "at": "2026-12-08T19:10:51Z", "cache_creation_input_tokens": 235922, "cache_read_input_tokens": 6913441, "input_tokens": 240, "output_tokens": 72783}
