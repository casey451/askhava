# Ask Hava build status

Updated 2026-12-09T09:41:13Z by runner 5a36aa777ec7 (actions).

**Idle since 09:39Z; 829 of 966 done; week 57% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 829 of 966 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 09:39Z (no task in progress)
- **Week:** 57% used, 80.0M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 09:41Z, 0 min before this update
- **Keeper:** last ran 09:41Z, next wake 10:01Z

## Needs attention
- BLOCKED T532: Ally: failure
Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing)
          |                                                 ^
      221 |   return seeded;
      222 | }
      223 |
        at paidPick (/home/runner/work/askhava/askhava/tests/e2e/j3.ts:220:49)
        at step3Refund (/home/runner/work/askhava/askhava/tests/e2e/j3.ts:226:16)
        at /home/runner/work/askhava/askhava/tests/a11y/j3_keyboard.spec.ts:150:3
    Error Context: test-results/a11y/j3_keyboard-A11Y-005-A11Y--0a910-t-three-widths-on-each-page-late/error-context.md
    Error Context: test-results/a11y/j3_keyboard-A11Y-005-A11Y--0a910-t-three-widths-on-each-page-late/error-context.md
  Slow test file: [late] › tests/a11y/j_full_keyboard.spec.ts (9.4m)
  Consider running tests from slow files in parallel. See: https://playwright.dev/docs/test-parallel
  1 failed
    [late] › tests/a11y/j3_keyboard.spec.ts:142:1 › A11Y-005 A11Y-021 J3 keyboard-only: sign-in, pause, refund, fee mode, safe mode, audit log, closing checks; axe at three widths on each page 
  1616 passed (21.6m)
##[error]Process completed with exit code 1.
- BLOCKED T636: plan gap reported: PLAN GAP: outside ownership: app/picks/src/confirm_reminders.rs, tests/integration/tests/pick_ended.rs
Spanish lapse text (confirm_reminders.rs:357) ends "Al elegir, acepta los Términos" but app/intake/src/service.rs:1778 stores assent_line terms_line(Es) = "Al elegir, usted acepta los Términos" (TERMS-033). Smallest plan change: let T636 change the Spanish lapse sentence to "usted acepta" (and pick_ended.rs:383), or add app/intake/src/service.rs to T636 so assent_line stores the sent line. Also DOC-ONLY: app/picks/NOTES.md:369 wording per D-6976. Reviewer confirmed: PLAN-GAP: CONFIRMED.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T636 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T637: Ci: failure; E2e: failure
E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_late.sh, D-6860)
NOTICE:  database "askhava_ci_late_1" does not exist, skipping
late 1: j1_full.spec.ts exit 0 in 83s
passed 1
NOTICE:  database "askhava_ci_late_2" does not exist, skipping
late 2: j1_homeowner.spec.ts exit 0 in 29s
passed 11
NOTICE:  database "askhava_ci_late_3" does not exist, skipping
late 3: j2_full.spec.ts exit 0 in 443s
passed 1
NOTICE:  database "askhava_ci_late_4" does not exist, skipping
late 4: j3_operator.spec.ts exit 0 in 181s
passed 1
NOTICE:  database "askhava_ci_late_5" does not exist, skipping
Ci failed at step: All five jobs passed
Checks: success, Lint and slow tests: success, Python: success, Coverage: success, E2e: failure
##[error]Process completed with exit code 1.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T636 (since 2026-12-09T09:39:23Z, no attempt used; a plan change fixes it): outside ownership: app/picks/src/confirm_reminders.rs, tests/integration/tests/pick_ended.rs
- Strict plan check red: 11 problem(s) on tasks still to run (+58 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T636 | Record the PICK-016 Terms line whenever a LIST or lapse text | BLOCKED | 2 | 3 min | 09:39Z | PLAN GAP: outside ownership: app/picks/src/confirm_reminders.rs, tests/integration/tests/pick_ended.rs / Spanish lapse t |
| T636 | Record the PICK-016 Terms line whenever a LIST or lapse text | QUEUED | 1 | 63 min | 09:27Z |  |
| T852 | Journey J1 variants: Spanish homeowner and the urgent no-saf | MERGE_PENDING | 3 | 58 min | 09:21Z | Reviewer after fix round (head 7f458e9f67fb32197546b9387c00f3b11f834bd7) still FINDINGS: / 1. tests/e2e/j1_full_variants |
| T970 | Sentinel journey seams and strict checkpoint inventory | MERGE_PENDING | 5 | 113 min | 09:11Z | PLAN GAP: tests/e2e/j4.ts:231 (step1Retries, setFaults twilio suspended): the unchanged J4 sends and shows no Quote link |
| T532 | Journeys J1 and J2 full variants, keyboard-only | check_failed | 3 | 79 min | 08:08Z | Reviewer 2 on head b21c5500a58061cb2445c85428d49546b4a289b1: REVIEW-VERDICT: FINDINGS. Finding (1) J2-after-J1 is fixed  |
| T852 | Journey J1 variants: Spanish homeowner and the urgent no-saf | QUEUED | 2 | 37 min | 08:07Z |  |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | done | 5 | 56 min | 07:23Z | Budget stop. Worker committed 17143af9fe (spec seeds, timeouts, D-6895). Local run: LIC-019 passed; TXT-035/036, PICK-03 |
| T852 | Journey J1 variants: Spanish homeowner and the urgent no-saf | QUEUED | 1 | 24 min | 07:18Z |  |
| T970 | Sentinel journey seams and strict checkpoint inventory | BLOCKED | 4 | 3 min | 06:36Z |  |
| T637 | site: the /request transcript reflows at 320px (a long link  | check_failed | 3 | 56 min | 05:05Z | Ci: failure; Checks: failure / Checks failed at step: TypeScript checks and npm audit / added 103 packages, and audited  |
| T598 | Browser-tamper test, part 4: the three remaining link routes | done | 1 | 81 min | 05:01Z |  |
| T692 | server and site: the web chat stamps its turns on the compos | done | 1 | 78 min | 04:54Z |  |
| T970 | Sentinel journey seams and strict checkpoint inventory | BLOCKED | 3 | 31 min | 03:54Z |  |
| T694 | Ci's E2e job and the Ally job get 60 minutes, so the growing | done | 2 | 53 min | 03:09Z | Ci: failure; Checks: failure / Checks failed at step: Rust dependency audit (cargo-audit, cargo-deny) / │   │       ├──  |
| T637 | site: the /request transcript reflows at 320px (a long link  | check_failed | 2 | 57 min | 02:46Z |  |
| T693 | calls, picks, intake: the who's-calling and missed-call text | done | 1 | 92 min | 01:45Z |  |
| T970 | Sentinel journey seams and strict checkpoint inventory | BLOCKED | 2 | 9 min | 01:38Z |  |
| T694 | Ci's E2e job and the Ally job get 60 minutes, so the growing | check_failed | 1 | 52 min | 01:24Z |  |
| T637 | site: the /request transcript reflows at 320px (a long link  | check_failed | 1 | 68 min | 00:43Z |  |
| T970 | Sentinel journey seams and strict checkpoint inventory | BLOCKED | 1 | 5 min | 23:37Z |  |
| T532 | Journeys J1 and J2 full variants, keyboard-only | BLOCKED | 2 | 84 min | 21:17Z |  |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | check_failed | 4 | 89 min | 21:17Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 463 of 736 (62.9%) · partial 266 · unstarted 7
**Tasks merged (throughput only):** 829 of 966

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
- Pacing (session_reading 2026-12-09T09:30:21Z (week)): week: 114.0M used, 80.0M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-25T01:11:39Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 472 of 487 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T636", "at": "2026-12-09T09:39:23Z", "cache_read_input_tokens": 272262, "output_tokens": 7081, "cache_creation_input_tokens": 47368, "input_tokens": 24}
