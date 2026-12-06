# Ask Hava build status

Updated 2026-12-06T04:44:05Z by runner 0a45e467b5de (manual).

**Building: T546 in progress since 03:59Z; 798 of 934 done; week 18% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 798 of 934 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 3: T546 claimed 03:59Z, lease until 07:15Z
- **Week:** 18% used, 156.5M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 04:35Z, 8 min before this update
- **Keeper:** last ran 04:35Z, next wake 07:18Z

## Needs attention
- CLAIMS STOPPED: nightly success on ddef40e5b15c, failures_since_green 0; no stage passed its exit test
- BLOCKED T801: over budget: Runner smoke red on f50ffb10955b (reviewer-approved head): cargo test -p askhava-quotes --lib fails tests::update_texts::td_txt_25_every_homeowner_template_is_scanned_or_left_out at app/quotes/src/tests/update_texts.rs:153: "web_existing_text_request: scanned false, left out false". The new copy key web_existing_text_request (app/messaging/templates/en.json, es.json) must be listed as scanned or left out in the quotes update_texts test (or its list); budget was stop so no fix round ran.; the last pre-hand-in gate before it: runner smoke red on f50ffb10955b (bash scripts/smoke.sh, D-3530):
test; split the task or fix the plan, then run `python3 -m runner --requeue T801 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T994: plan gap reported: PLAN GAP: outside ownership: tests/integration/tests/voice_calls.rs
Smoke red on 60edf62f41: td_call_06_no_route_lets_a_business_text_a_homeowner (voice_calls.rs:251) panics with `{job_type} in en`. Its fixed `slots` allow-list (voice_calls.rs:231-242) lacks {fee}, {job_type}, {town}, which appear only in T994's new pick_notice_email and pick_notice_email_free templates (en.json, es.json). T994 does not own voice_calls.rs. Smallest plan change: let T994 add "{fee}", "{job_type}", "{town}" to that list in sorted order, nothing else; log in docs/decisions.md. Reviewer confirmed (GAP-CONFIRMED). ; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T994 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T994 (since 2026-12-06T02:55:57Z, no attempt used; a plan change fixes it): outside ownership: tests/integration/tests/voice_calls.rs
- Strict plan check red: 17 problem(s) on tasks still to run (+406 on DONE tasks); first: T507: stored context_pct 32% but it measures 40%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T547 | Stand-ins (harness): the fake Twilio accepts the fake busine | MERGE_PENDING | 1 | 45 min | 04:30Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 2 | 119 min | 04:30Z | Runner smoke red on f50ffb10955b (reviewer-approved head): cargo test -p askhava-quotes --lib fails tests::update_texts: |
| T546 | intake: remove the unused `service::receive_chat` after the  | QUEUED | 1 | 27 min | 03:37Z | review_missing on 77d936790f55 (D-3728): not proven reviewed or worker-made / (b) b34851e79f99 T546 review: keep the acc |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 3 | 92 min | 02:55Z | PLAN GAP: outside ownership: tests/integration/tests/voice_calls.rs / Smoke red on 60edf62f41: td_call_06_no_route_lets_ |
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
| T892 | intake: the web update choice's storage: step 11a's once-per | done | 1 | 60 min | 16:44Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | done | 2 | 3 h 7 min | 12:32Z | Reviewer after findings round (head e96695c14864e1b8304307467154940ee91a17ba): FINDINGS. Privacy, INT-038: app/site/src/ |
| T719 | intake: a request with no job yet gets INT-019's no-reply wa | done | 1 | 115 min | 10:19Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | QUEUED | 1 | 46 min | 09:12Z |  |
| T860 | intake and site: the card on the chat page (step 12); the ti | done | 3 | 2 h 28 min | 07:18Z | PLAN GAP: outside ownership: app/messaging/src/update_emails.rs / T860 must add ("cards_out_web", Shape::Capped) to UPDA |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 728 · unstarted 8
**Tasks merged (throughput only):** 798 of 934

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
| security | 0 | 52 | 3 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-06T03:38:39Z (week)): week: 37.5M used, 156.5M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-21T01:05:47Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 441 of 469 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 3: T546 (lease until 2026-12-06T07:15:38Z)

## Last usage reading
- {"task": "T801", "at": "2026-12-06T04:30:29Z", "cache_creation_input_tokens": 299485, "input_tokens": 329, "cache_read_input_tokens": 10283989, "output_tokens": 70780}
