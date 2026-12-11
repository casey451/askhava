# Ask Hava build status

Updated 2026-12-11T14:15:27Z by runner 196be096bce4 (actions).

**Building: T809 in progress since 14:13Z; 856 of 982 done; week 16% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 856 of 982 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T809 claimed 14:13Z, lease until 17:13Z
- **Week:** 16% used, 162.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 13:26Z, 48 min before this update
- **Keeper:** last ran 11:15Z, next wake 16:55Z

## Needs attention
- BLOCKED T120: Ci: failure; E2e: failure
E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_late.sh, D-6860)
late 4: j1_j2_web_email.spec.ts exit 0 in 143s
passed 9
NOTICE:  database "askhava_ci_late_5" does not exist, skipping
late 5: j2_full.spec.ts exit 0 in 448s
passed 1
NOTICE:  database "askhava_ci_late_6" does not exist, skipping
late 6: j2_full_variants.spec.ts exit 0 in 1328s
passed 6
NOTICE:  database "askhava_ci_late_7" does not exist, skipping
late 7: j3_operator.spec.ts exit 0 in 180s
passed 1
NOTICE:  database "askhava_ci_late_8" does not exist, skipping
late 8: j4_outage.spec.ts exit 0 in 98s
passed 1
NOTICE:  database "askhava_ci_late_9" does not exist, skipping
Ci failed at step: All five jobs passed
Checks: success, Lint and slow tests: success, Python: success, Coverage: success, E2e: failure
##[error]Process completed with exit code 1.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T855 (since 2026-12-11T14:13:40Z, no attempt used; a plan change fixes it): T855: prompt kit/prompts/T855.md is missing; run scripts/gen_prompts.py; T855: branch claude/task/T855-plan-health is named by its requirements, tests or reads, but neither it nor a dependency owns it and it does not exist yet
- Strict plan check red: 8 problem(s) on tasks still to run (+72 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | check_failed | 3 | 65 min | 08:09Z | Reviewer after the findings round, head 2330cf778addcc6ad27d47c6c833d76bd1cf8a11, ended FINDINGS: / - tests/e2e/sentinel |
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | QUEUED | 2 | 29 min | 06:50Z |  |
| T120 | Sentinel test: J1 to J4 leave no contact detail outside the  | QUEUED | 1 | 45 min | 06:09Z |  |
| T968 | Privacy sentinel: full J2 journey | done | 5 | 56 min | 04:08Z | PLAN GAP: outside ownership: tests/e2e/j2_full.ts / tests/e2e/j2_full.ts:108,393,447 belongs to T851/T970/T960, not T968 |
| T809 | English /request shows the English consent first, the Spanis | check_failed | 3 | 54 min | 00:51Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T809 | English /request shows the English consent first, the Spanis | check_failed | 2 | 68 min | 23:02Z |  |
| T968 | Privacy sentinel: full J2 journey | BLOCKED | 4 | 47 min | 21:18Z |  |
| T533 | Journeys J1 and J2 in web-and-email mode (TD-TXT-15's J1 and | done | 4 | 61 min | 21:09Z | PLAN GAP: outside ownership: tests/e2e/journey_proof.ts. proveJourney (journey_proof.ts:226-229, T955) demands a preRele |
| T818 | BIZ-046 consent text: "a Laftly masked number", not "an" (re | done | 2 | 59 min | 20:50Z | PLAN GAP: app/portals/src/business_portal.rs:405, tests/integration/tests/no_business_calls.rs:219 outside T818 ownershi |
| T298 | adapters: the AI endpoint settings and the real Claude clien | done | 1 | 66 min | 17:07Z |  |
| T631 | tests (harness): auto-confirm's signed-in business gets an A | done | 1 | 44 min | 17:04Z |  |
| T987 | Owner digest: prevent unintended acknowledgment (O07) | done | 2 | 66 min | 15:03Z | Ally: failure / Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing) /  |
| T845 | journey_proof: bare 7 digits only on digit boundaries, so re | done | 1 | 46 min | 14:42Z |  |
| T844 | j1_full_variants: seed the urgent-case candidate after dayti | done | 1 | 34 min | 14:29Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 486 of 736 (66.0%) · partial 243 · unstarted 7
**Tasks merged (throughput only):** 856 of 981

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 14 | 12 | 3 | 29 |
| businesses | 39 | 18 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
| fees | 23 | 29 | 0 | 52 |
| intake | 24 | 20 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 32 | 13 | 0 | 45 |
| ops-recovery | 31 | 22 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 32 | 24 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 27 | 26 | 2 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 28 | 2 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-11T11:14:05Z (week)): week: 32.0M used, 162.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-28T05:30:55Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 499 of 509 done
- stage 6: 0 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T809 (lease until 2026-12-11T17:13:40Z)

## Last usage reading
- {"task": "T120", "at": "2026-12-11T08:09:51Z", "cache_read_input_tokens": 3023995, "input_tokens": 122, "output_tokens": 28181, "cache_creation_input_tokens": 102732}
