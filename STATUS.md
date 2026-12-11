# Ask Hava build status

Updated 2026-12-11T04:11:41Z by runner 770664e03482 (actions).

**Idle since 04:08Z; 855 of 981 done; week 15% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 855 of 981 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 04:08Z (no task in progress)
- **Week:** 15% used, 166.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 04:11Z, 0 min before this update
- **Keeper:** last ran 04:11Z, next wake 04:31Z

## Needs attention
- BLOCKED T809: Ci: failure; E2e: failure
E2e failed at step: The journeys (npx playwright test tests/e2e --project main)
  ✓  172 [main] › tests/e2e/site_speed.spec.ts:219:3 › WEB-030: /how-it-works loads no script and preloads the two first-screen fonts, each used (62ms)
  ✓  173 [main] › tests/e2e/site_speed.spec.ts:219:3 › WEB-030: /es/how-it-works loads no script and preloads the two first-screen fonts, each used (73ms)
  ✓  174 [main] › tests/e2e/site_speed.spec.ts:219:3 › WEB-030: /accessibility loads no script and preloads the two first-screen fonts, each used (70ms)
  ✓  175 [main] › tests/e2e/site_speed.spec.ts:219:3 › WEB-030: /es loads no script and preloads the two first-screen fonts, each used (63ms)
  ✓  176 [main] › tests/e2e/site_speed.spec.ts:219:3 › WEB-030: /business loads no script and preloads the two first-screen fonts, each used (80ms)
  ✓  177 [main] › tests/e2e/site_speed.spec.ts:219:3 › WEB-030: /es/business loads no script and preloads the two first-screen fonts, each used (83ms)
  ✓  178 [main] › tests/e2e/site_speed.spec.ts:219:3 › WEB-030: /business/help loads no script and preloads the two first-screen fonts, each used (67ms)
  ✘  179 [main] › tests/e2e/site_speed.spec.ts:227:1 › WEB-030: planted script elements, script requests and font preloads fail (86ms)
##[error]  1) [main] › tests/e2e/site_speed.spec.ts:227:1 › WEB-030: planted script elements, script requests and font preloads fail 
Ci failed at step: All five jobs passed
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 8 problem(s) on tasks still to run (+71 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T968 | Privacy sentinel: full J2 journey | MERGE_PENDING | 5 | 56 min | 04:08Z | PLAN GAP: outside ownership: tests/e2e/j2_full.ts / tests/e2e/j2_full.ts:108,393,447 belongs to T851/T970/T960, not T968 |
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
| T807 | Portal job page and homeowner home: the main action is the b | done | 1 | 72 min | 12:23Z |  |
| T818 | BIZ-046 consent text: "a Laftly masked number", not "an" (re | BLOCKED | 1 | 1 min | 11:56Z |  |
| T808 | Home page: one promise said once, the fee card, and BIZ-030' | done | 2 | 63 min | 11:13Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T987 | Owner digest: prevent unintended acknowledgment (O07) | check_failed | 1 | 78 min | 11:04Z |  |
| T982 | Owner CSV: fresh factor before export (O01) | done | 2 | 62 min | 10:40Z | Ally: failure / Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing) /  |
| T982 | Owner CSV: fresh factor before export (O01) | check_failed | 1 | 65 min | 08:56Z |  |
| T709 | licensing: a ROC check's checked_at follows the caller's clo | done | 3 | 99 min | 08:56Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T806 | site.css: portal and shared-chrome polish from the UI audit  | done | 2 | 74 min | 08:41Z | PLAN GAP: tests/a11y/reflow_spacing.spec.ts:74 (A11Y-009 hidden-control check, a protected test this task does not own)  |
| T296 | ai: a 3-second reply budget for AI calls a homeowner's reply | done | 2 | 45 min | 08:15Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T842 | j1_full: J2's cardDay guard before importRoc so the open-car | done | 2 | 33 min | 08:00Z | Ci: failure; E2e: failure / E2e failed at step: The journeys (npx playwright test tests/e2e --project main), The late jo |
| T934 | intake: the own-age stop stops purging adults on non-age num | done | 1 | 86 min | 06:48Z |  |
| T296 | ai: a 3-second reply budget for AI calls a homeowner's reply | check_failed | 1 | 49 min | 06:07Z |  |
| T842 | j1_full: J2's cardDay guard before importRoc so the open-car | check_failed | 1 | 47 min | 05:52Z |  |
| T808 | Home page: one promise said once, the fee card, and BIZ-030' | check_failed | 1 | 72 min | 05:47Z |  |
| T806 | site.css: portal and shared-chrome polish from the UI audit  | BLOCKED | 1 | 44 min | 05:09Z |  |
| T809 | English /request shows the English consent first, the Spanis | BLOCKED | 1 | 1 min | 04:37Z |  |
| T709 | licensing: a ROC check's checked_at follows the caller's clo | check_failed | 2 | 2 h 22 min | 04:18Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 486 of 736 (66.0%) · partial 243 · unstarted 7
**Tasks merged (throughput only):** 855 of 981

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
- Pacing (session_reading 2026-12-11T02:24:18Z (week)): week: 28.0M used, 166.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-27T18:55:39Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 498 of 508 done
- stage 6: 0 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T968", "at": "2026-12-11T04:08:58Z", "cache_read_input_tokens": 1916292, "cache_creation_input_tokens": 92411, "output_tokens": 18813, "input_tokens": 86}
