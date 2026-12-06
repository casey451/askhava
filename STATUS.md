# Ask Hava build status

Updated 2026-12-06T17:18:26Z by runner af5eb7b08309 (actions).

**Building: T119 in progress since 16:41Z; 805 of 937 done; week 21% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 805 of 937 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 2: T119 claimed 16:41Z, lease until 20:18Z
- **Week:** 21% used, 153.6M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 17:17Z, 0 min before this update
- **Keeper:** last ran 16:08Z, next wake 16:28Z

## Needs attention
- BLOCKED T901: over budget: Budget stop after fix round. Reviewer 1 findings (head dd127889a1): (1) stopped session got no INT-004 911 text before INT-038 age line (web_chat.rs:336); (2) STOP on verified 13-17 session blocked by age bar before opt-out; (3) Spanish lost after stop (forget_session cleared language). Fix commit bdce4715a6 addresses all three with tests td_int_64_emergency_first_after_stop, td_int_64_spanish_kept_after_stop, td_int_64_stop_after_teen_stop_opts_out (web_age_bar 52/52). Not run: cargo fmt --check, clippy, web_chat_stops, web_chat_order_steps, web_card_address_list, web_dispatch_zip, prehandin.; split the task or fix the plan, then run `python3 -m runner --requeue T901 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T568: plan gap reported: PLAN GAP: outside ownership: app/messaging/templates/en.json, app/messaging/templates/es.json, app/messaging/src/update_emails.rs, app/intake/src/job_texts.rs
Evidence: DONE_TEMPLATE (text_pick_done, app/picks/src/service.rs:64) text at en.json:337 has no business placeholder, but PICK-045 needs "<Business> has your pick"; the prompt says T568 owns no customer copy. text_pick_done is in TEXT_ONLY_UPDATES (app/messaging/src/update_emails.rs:56), so no email fallback exists for an opted-out homeowner, which the prompt requires; no pick-done email template exists. Reviewer confirmed (GAP-VERDICT:; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T568 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T567: plan gap reported: PLAN GAP: outside ownership: tests/e2e/j3.ts
Reviewer-confirmed (head b46b46749d4f59ce95b210ddc8c2c339be112eb9): J3 step 4 (step4FeeMode, tests/e2e/j3.ts:279-282, run by j3_operator.spec.ts) switches to flat fee mode, stores an old-version authorization row, presses Confirm with pm_card_visa and expects the removed refusal text "Accept the updated card authorization in your portal, then confirm. Nothing was charged." and standInCharges == []. With T567's behaviour (confirm_pay.rs:1848) the press records a new-version authorization row and charges, so the required E2e job and Ci go red. Smalles; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T567 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T568 (since 2026-12-06T16:06:25Z, no attempt used; a plan change fixes it): outside ownership: app/messaging/templates/en.json, app/messaging/templates/es.json, app/messaging/src/update_emails.rs, app/intake/src/job_texts.rs
- PLAN GAP T567 (since 2026-12-06T17:14:01Z, no attempt used; a plan change fixes it): outside ownership: tests/e2e/j3.ts
- Strict plan check red: 19 problem(s) on tasks still to run (+408 on DONE tasks); first: T119: stored context_pct 12% but it measures 20%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T567 | Confirm press records the FEE-015 authorization for a busine | BLOCKED | 1 | 39 min | 17:14Z | PLAN GAP: outside ownership: tests/e2e/j3.ts / Reviewer-confirmed (head b46b46749d4f59ce95b210ddc8c2c339be112eb9): J3 st |
| T568 | A quote-page pick sends the homeowner the PICK-045 Done text | BLOCKED | 1 | 6 min | 16:06Z | PLAN GAP: outside ownership: app/messaging/templates/en.json, app/messaging/templates/es.json, app/messaging/src/update_ |
| T539 | site (harness): mount `POST /request/photos` behind its guar | done | 1 | 88 min | 15:50Z |  |
| T535 | intake (harness): the chat-only consent exemption goes (T801 | done | 1 | 72 min | 15:29Z |  |
| T901 | intake (harness): a web chat session that states an age unde | BLOCKED | 1 | 67 min | 15:21Z | Budget stop after fix round. Reviewer 1 findings (head dd127889a1): (1) stopped session got no INT-004 911 text before I |
| T801 | site and server (harness): the chat page shows web dispatch' | done | 5 | 66 min | 13:27Z | Runner smoke red on f50ffb10955b (reviewer-approved head): cargo test -p askhava-quotes --lib fails tests::update_texts: |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 3 | 43 min | 13:13Z | PLAN GAP: app/payments/src/service.rs:343-379 (may_confirm refuses with NewAuthorizationNeeded; app/portals/src/confirm_ |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 6 | 26 min | 12:53Z | PLAN GAP: outside ownership: app/portals/src/confirm_pay.rs, app/payments/src/service.rs / No served path records a busi |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 2 | 31 min | 11:40Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 5 | 27 min | 11:35Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | check_failed | 4 | 68 min | 10:56Z |  |
| T994 | messaging and server: every pick-notice email carries the re | done | 4 | 72 min | 10:11Z | PLAN GAP: outside ownership: tests/integration/tests/voice_calls.rs / Smoke red on 60edf62f41: td_call_06_no_route_lets_ |
| T566 | Tests (harness): voice_calls template slot list gains T994's | done | 1 | 28 min | 08:13Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 3 | 38 min | 08:12Z |  |
| T546 | intake: remove the unused `service::receive_chat` after the  | done | 2 | 94 min | 05:34Z | review_missing on 77d936790f55 (D-3728): not proven reviewed or worker-made / (b) b34851e79f99 T546 review: keep the acc |
| T547 | Stand-ins (harness): the fake Twilio accepts the fake busine | done | 1 | 45 min | 04:30Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 2 | 119 min | 04:30Z |  |
| T546 | intake: remove the unused `service::receive_chat` after the  | QUEUED | 1 | 27 min | 03:37Z |  |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 3 | 92 min | 02:55Z |  |
| T876 | intake and messaging: a web-only homeowner with an email get | done | 2 | 57 min | 01:29Z | Ci: failure; E2e: failure / E2e failed at step: The journeys (npx playwright test tests/e2e) / {"timestamp":"2026-12-05T |
| T545 | intake (harness): the chat-run web request runs on web dispa | done | 2 | 110 min | 01:19Z | Worker hit budget stop with 3 local commits (8f81d3dc5c, 96d1d8b79d, 69888c4ec4). Open PLAN GAPs: (1) tests/integration/ |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 2 | 58 min | 00:37Z |  |
| T876 | intake and messaging: a web-only homeowner with an email get | check_failed | 1 | 59 min | 23:30Z |  |
| T545 | intake (harness): the chat-run web request runs on web dispa | BLOCKED | 1 | 47 min | 22:08Z |  |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 1 | 21 min | 21:44Z |  |
| T760 | intake: an ALSO job opened before the ZIP gets its coverage  | done | 1 | 66 min | 21:41Z |  |
| T878 | intake: the web chat asks once how to send quote updates (Em | done | 2 | 59 min | 20:30Z | Budget stop after the fix round. Head 95ec4ded65 adds tests for the branches review 1 found untested (Text/Both while li |
| T736 | intake: a later text in an open request joins her job or ope | done | 1 | 116 min | 19:55Z |  |
| T878 | intake: the web chat asks once how to send quote updates (Em | BLOCKED | 1 | 37 min | 18:32Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 449 of 736 (61.0%) · partial 279 · unstarted 8
**Tasks merged (throughput only):** 805 of 937

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 11 | 15 | 3 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 21 | 14 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 16 | 28 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 27 | 18 | 0 | 45 |
| ops-recovery | 30 | 23 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 29 | 27 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 28 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-06T16:07:27Z (week)): week: 40.4M used, 153.6M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-21T14:29:54Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 448 of 472 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T119 (lease until 2026-12-06T20:18:26Z)

## Last usage reading
- {"task": "T567", "at": "2026-12-06T17:14:01Z", "input_tokens": 159, "cache_read_input_tokens": 6601218, "cache_creation_input_tokens": 183157, "output_tokens": 51930}
