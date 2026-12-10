# Ask Hava build status

Updated 2026-12-10T11:56:01Z by runner c4800c16d40e (actions).

**Building: T807 in progress since 11:11Z; 845 of 979 done; week 77% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 845 of 979 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 4: T807 claimed 11:11Z, lease until 14:46Z
- **Week:** 77% used, 39.4M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 11:55Z, 0 min before this update
- **Keeper:** last ran 11:42Z, next wake 14:20Z

## Needs attention
- BLOCKED T533: plan gap reported: PLAN GAP: outside ownership: tests/e2e/journey_proof.ts. proveJourney (journey_proof.ts:226-229, T955) demands a preRelease webLog capture for every surface, but the keyed-web log is 0 bytes in web-and-email journeys (D-6923 narrows it); J1 stops at "journey proof: missing webLog capture". Reviewer (head 747645058d91294702102845e96d88007093c1bc) confirmed this half. Licensing half (license_check.checked_at uses clock_timestamp(), migration 0050:55; service.rs:310-317, :353; confirm.rs:164 freshness by app clock, J2 Confirm refused after J1 moves the clock ~28h) is NOT confirmed as outside owne; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T533 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T818: plan gap reported: PLAN GAP: app/portals/src/business_portal.rs:405, tests/integration/tests/no_business_calls.rs:219 outside T818 ownership. The portal copy "calling on an {name}" lives in app/portals/src/business_portal.rs:405 (not the owned app/server/src/business_portal.rs, which has no such text) and is pinned by tests/integration/tests/no_business_calls.rs:219. Smallest plan change: replace app/server/src/business_portal.rs with app/portals/src/business_portal.rs and add tests/integration/tests/no_business_calls.rs to T818 scope (5 owned files; raise size budget). Reviewer confirmed with grep -rn 'calling ; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T818 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T809: plan gap reported: PLAN GAP: outside ownership: tests/e2e/web_chat.spec.ts. Line 122 asserts spanish < english (test TD-CON-10 TD-WEB-01 CON-025 WEB-006 WEB-014 AI-026, owner T594), so the reorder T809 asks for fails it. Smallest plan change: give T809 that file and change only that check to english < spanish < adult (title: English consent text, Spanish draft, ...), logged under D-7035. Reviewer confirmed: tests/e2e/web_chat.spec.ts:117-122, app/site/templates/request.html:48 and :52; T809 owns only request.html in kit/tasks.json.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T809 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T533 (since 2026-12-09T20:46:02Z, no attempt used; a plan change fixes it): outside ownership: tests/e2e/journey_proof.ts. proveJourney (journey_proof.ts:226-229, T955) demands a preRelease webLog capture for every surface, but the keyed-web log is 0 bytes in web-and-email journeys (D-6923 narrows it); J1 stops at "journey proof: missing webLog capture". Reviewer (head 747645058d91294702102845e96d88007093c1bc) confirmed this half. Licensing half (license_check.checked_at uses clock_timestamp(), migration 0050:55; service.rs:310-317, :353; confirm.rs:164 freshness by app clock, J2 Confirm refused after J1 moves the clock ~28h) is NOT confirmed as outside ownership: reviewer suggests running J2 before J1 in the owned spec (J1 seedHvac stamps checks with the app clock, j1_full.ts:239, 268) and dropping freshRoc's long jump; unproven.
- PLAN GAP T809 (since 2026-12-10T04:37:25Z, no attempt used; a plan change fixes it): outside ownership: tests/e2e/web_chat.spec.ts. Line 122 asserts spanish < english (test TD-CON-10 TD-WEB-01 CON-025 WEB-006 WEB-014 AI-026, owner T594), so the reorder T809 asks for fails it. Smallest plan change: give T809 that file and change only that check to english < spanish < adult (title: English consent text, Spanish draft, ...), logged under D-7035. Reviewer confirmed: tests/e2e/web_chat.spec.ts:117-122, app/site/templates/request.html:48 and :52; T809 owns only request.html in kit/tasks.json.
- Strict plan check red: 6 problem(s) on tasks still to run (+70 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T818 | BIZ-046 consent text: "a Laftly masked number", not "an" (re | BLOCKED | 1 | 1 min | 11:56Z | PLAN GAP: app/portals/src/business_portal.rs:405, tests/integration/tests/no_business_calls.rs:219 outside T818 ownershi |
| T808 | Home page: one promise said once, the fee card, and BIZ-030' | MERGE_PENDING | 2 | 63 min | 11:13Z | Ci: failure; E2e: failure / E2e failed at step: The late journeys, each on its own new database and clock (scripts/e2e_l |
| T987 | Owner digest: prevent unintended acknowledgment (O07) | MERGE_PENDING | 1 | 78 min | 11:04Z |  |
| T982 | Owner CSV: fresh factor before export (O01) | MERGE_PENDING | 2 | 62 min | 10:40Z | Ally: failure / Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing) /  |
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
| T809 | English /request shows the English consent first, the Spanis | BLOCKED | 1 | 1 min | 04:37Z | PLAN GAP: outside ownership: tests/e2e/web_chat.spec.ts. Line 122 asserts spanish < english (test TD-CON-10 TD-WEB-01 CO |
| T709 | licensing: a ROC check's checked_at follows the caller's clo | check_failed | 2 | 2 h 22 min | 04:18Z |  |
| T703 | journey_proof: proveJourney takes an explicit webLog narrowi | done | 2 | 45 min | 02:33Z | Ally: failure / Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing) /  |
| T969 | Privacy sentinel: full J3 and J4 journeys | done | 3 | 49 min | 01:29Z | Ci: failure; E2e: failure; Ally: failure / Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, ke |
| T709 | licensing: a ROC check's checked_at follows the caller's clo | QUEUED | 1 | 61 min | 00:59Z |  |
| T703 | journey_proof: proveJourney takes an explicit webLog narrowi | check_failed | 1 | 49 min | 00:35Z |  |
| T968 | Privacy sentinel: full J2 journey | BLOCKED | 3 | 18 min | 23:37Z | PLAN GAP: outside ownership: tests/e2e/j2_full.ts / tests/e2e/j2_full.ts:108,393,447 belongs to T851/T970/T960, not T968 |
| T969 | Privacy sentinel: full J3 and J4 journeys | check_failed | 2 | 51 min | 21:48Z |  |
| T968 | Privacy sentinel: full J2 journey | check_failed | 2 | 55 min | 21:47Z |  |
| T699 | J1 keyboard journey imports the ROC list before its request, | done | 1 | 38 min | 21:24Z |  |
| T533 | Journeys J1 and J2 in web-and-email mode (TD-TXT-15's J1 and | BLOCKED | 3 | 39 min | 20:46Z | PLAN GAP: outside ownership: tests/e2e/journey_proof.ts. proveJourney (journey_proof.ts:226-229, T955) demands a preRele |
| T697 | Ci's E2e job gets 120 minutes, so the sentinel and web-and-e | done | 1 | 44 min | 14:47Z |  |
| T532 | Journeys J1 and J2 full variants, keyboard-only | done | 4 | 71 min | 14:44Z | Reviewer 2 on head b21c5500a58061cb2445c85428d49546b4a289b1: REVIEW-VERDICT: FINDINGS. Finding (1) J2-after-J1 is fixed  |
| T696 | Sentinel helper (harness): a checkpoint accepts an idle keye | done | 1 | 68 min | 14:04Z |  |
| T637 | site: the /request transcript reflows at 320px (a long link  | done | 5 | 54 min | 13:46Z | Ci: failure; Checks: failure / Checks failed at step: TypeScript checks and npm audit / added 103 packages, and audited  |
| T636 | Record the PICK-016 Terms line whenever a LIST or lapse text | done | 3 | 104 min | 12:28Z | PLAN GAP: outside ownership: app/picks/src/confirm_reminders.rs, tests/integration/tests/pick_ended.rs / Spanish lapse t |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 729 · unstarted 7
**Tasks merged (throughput only):** 845 of 979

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
| security | 0 | 53 | 2 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-10T11:42:29Z (week)): week: 154.6M used, 39.4M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-27T09:42:18Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 488 of 503 done
- stage 6: 0 of 124 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 4: T807 (lease until 2026-12-10T14:46:36Z)

## Last usage reading
- {"task": "T818", "at": "2026-12-10T11:56:00Z", "input_tokens": 20, "output_tokens": 3659, "cache_creation_input_tokens": 32344, "cache_read_input_tokens": 196231}
