# Ask Hava build status

Updated 2026-12-10T06:08:30Z by runner 2acbeddc6c61 (actions).

**Building: T934 in progress since 05:21Z; 840 of 979 done; week 74% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 840 of 979 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 2: T934 claimed 05:21Z, lease until 09:06Z
- **Week:** 74% used, 44.1M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 06:08Z, 0 min before this update
- **Keeper:** last ran 06:08Z, next wake 09:09Z

## Needs attention
- BLOCKED T533: plan gap reported: PLAN GAP: outside ownership: tests/e2e/journey_proof.ts. proveJourney (journey_proof.ts:226-229, T955) demands a preRelease webLog capture for every surface, but the keyed-web log is 0 bytes in web-and-email journeys (D-6923 narrows it); J1 stops at "journey proof: missing webLog capture". Reviewer (head 747645058d91294702102845e96d88007093c1bc) confirmed this half. Licensing half (license_check.checked_at uses clock_timestamp(), migration 0050:55; service.rs:310-317, :353; confirm.rs:164 freshness by app clock, J2 Confirm refused after J1 moves the clock ~28h) is NOT confirmed as outside owne; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T533 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T806: plan gap reported: PLAN GAP: tests/a11y/reflow_spacing.spec.ts:74 (A11Y-009 hidden-control check, a protected test this task does not own) fails the S1 skip link hidden until focus (288 page states: "text is clipped" and "is hidden"). Smallest plan change: a harness task lets that check pass a .skip-link that shows on focus, then S1 goes back in. Reviewer confirmed. The other nine items (S2, B1, B2, B3, B5, B14, O1, O3, H12) are committed at a3d86700aa, reviewer-approved.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T806 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T809: plan gap reported: PLAN GAP: outside ownership: tests/e2e/web_chat.spec.ts. Line 122 asserts spanish < english (test TD-CON-10 TD-WEB-01 CON-025 WEB-006 WEB-014 AI-026, owner T594), so the reorder T809 asks for fails it. Smallest plan change: give T809 that file and change only that check to english < spanish < adult (title: English consent text, Spanish draft, ...), logged under D-7035. Reviewer confirmed: tests/e2e/web_chat.spec.ts:117-122, app/site/templates/request.html:48 and :52; T809 owns only request.html in kit/tasks.json.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T809 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T533 (since 2026-12-09T20:46:02Z, no attempt used; a plan change fixes it): outside ownership: tests/e2e/journey_proof.ts. proveJourney (journey_proof.ts:226-229, T955) demands a preRelease webLog capture for every surface, but the keyed-web log is 0 bytes in web-and-email journeys (D-6923 narrows it); J1 stops at "journey proof: missing webLog capture". Reviewer (head 747645058d91294702102845e96d88007093c1bc) confirmed this half. Licensing half (license_check.checked_at uses clock_timestamp(), migration 0050:55; service.rs:310-317, :353; confirm.rs:164 freshness by app clock, J2 Confirm refused after J1 moves the clock ~28h) is NOT confirmed as outside ownership: reviewer suggests running J2 before J1 in the owned spec (J1 seedHvac stamps checks with the app clock, j1_full.ts:239, 268) and dropping freshRoc's long jump; unproven.
- PLAN GAP T809 (since 2026-12-10T04:37:25Z, no attempt used; a plan change fixes it): outside ownership: tests/e2e/web_chat.spec.ts. Line 122 asserts spanish < english (test TD-CON-10 TD-WEB-01 CON-025 WEB-006 WEB-014 AI-026, owner T594), so the reorder T809 asks for fails it. Smallest plan change: give T809 that file and change only that check to english < spanish < adult (title: English consent text, Spanish draft, ...), logged under D-7035. Reviewer confirmed: tests/e2e/web_chat.spec.ts:117-122, app/site/templates/request.html:48 and :52; T809 owns only request.html in kit/tasks.json.
- Strict plan check red: 6 problem(s) on tasks still to run (+64 on DONE tasks); first: T627: stored context_pct 28% but it measures 32%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T296 | ai: a 3-second reply budget for AI calls a homeowner's reply | MERGE_PENDING | 1 | 49 min | 06:07Z |  |
| T842 | j1_full: J2's cardDay guard before importRoc so the open-car | MERGE_PENDING | 1 | 47 min | 05:52Z |  |
| T808 | Home page: one promise said once, the fee card, and BIZ-030' | MERGE_PENDING | 1 | 72 min | 05:47Z |  |
| T806 | site.css: portal and shared-chrome polish from the UI audit  | BLOCKED | 1 | 44 min | 05:09Z | PLAN GAP: tests/a11y/reflow_spacing.spec.ts:74 (A11Y-009 hidden-control check, a protected test this task does not own)  |
| T809 | English /request shows the English consent first, the Spanis | BLOCKED | 1 | 1 min | 04:37Z | PLAN GAP: outside ownership: tests/e2e/web_chat.spec.ts. Line 122 asserts spanish < english (test TD-CON-10 TD-WEB-01 CO |
| T709 | licensing: a ROC check's checked_at follows the caller's clo | MERGE_PENDING | 2 | 2 h 22 min | 04:18Z | Worker reported PLAN GAP: with record_lookup setting checked_at = now, two older tests fail: daily_license_lists.rs (td_ |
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
| T695 | E2e seeds (harness): J3's picks dated by the app clock, psql | done | 1 | 52 min | 11:30Z |  |
| T637 | site: the /request transcript reflows at 320px (a long link  | BLOCKED | 4 | 42 min | 11:15Z |  |
| T968 | Privacy sentinel: full J2 journey | BLOCKED | 1 | 37 min | 10:44Z |  |
| T969 | Privacy sentinel: full J3 and J4 journeys | BLOCKED | 1 | 18 min | 10:26Z |  |
| T636 | Record the PICK-016 Terms line whenever a LIST or lapse text | BLOCKED | 2 | 3 min | 09:39Z |  |
| T636 | Record the PICK-016 Terms line whenever a LIST or lapse text | QUEUED | 1 | 63 min | 09:27Z |  |
| T852 | Journey J1 variants: Spanish homeowner and the urgent no-saf | done | 3 | 58 min | 09:21Z | Reviewer after fix round (head 7f458e9f67fb32197546b9387c00f3b11f834bd7) still FINDINGS: / 1. tests/e2e/j1_full_variants |
| T970 | Sentinel journey seams and strict checkpoint inventory | done | 5 | 113 min | 09:11Z | PLAN GAP: tests/e2e/j4.ts:231 (step1Retries, setFaults twilio suspended): the unchanged J4 sends and shows no Quote link |
| T532 | Journeys J1 and J2 full variants, keyboard-only | check_failed | 3 | 79 min | 08:08Z |  |
| T852 | Journey J1 variants: Spanish homeowner and the urgent no-saf | QUEUED | 2 | 37 min | 08:07Z |  |
| T853 | Journey J2 variants: both channels, reminder and lapse, the  | done | 5 | 56 min | 07:23Z | Budget stop. Worker committed 17143af9fe (spec seeds, timeouts, D-6895). Local run: LIC-019 passed; TXT-035/036, PICK-03 |
| T852 | Journey J1 variants: Spanish homeowner and the urgent no-saf | QUEUED | 1 | 24 min | 07:18Z |  |
| T970 | Sentinel journey seams and strict checkpoint inventory | BLOCKED | 4 | 3 min | 06:36Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 729 · unstarted 7
**Tasks merged (throughput only):** 840 of 979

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
- Pacing (session_reading 2026-12-10T05:10:20Z (week)): week: 149.9M used, 44.1M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-27T04:14:33Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 483 of 503 done
- stage 6: 0 of 124 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T934 (lease until 2026-12-10T09:06:59Z)

## Last usage reading
- {"task": "T296", "at": "2026-12-10T06:07:29Z", "cache_read_input_tokens": 1923582, "cache_creation_input_tokens": 95378, "output_tokens": 16741, "input_tokens": 86}
