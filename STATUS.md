# Ask Hava build status

Updated 2026-12-05T22:31:10Z by runner 886cb9c183f2 (actions).

**Building: T876 in progress since 22:30Z; 796 of 933 done; week 16% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 796 of 933 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 2: T876 claimed 22:30Z, lease until 01:30Z
- **Week:** 16% used, 162.0M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 22:19Z, 12 min before this update
- **Keeper:** last ran 22:11Z, next wake 22:31Z

## Needs attention
- BLOCKED T994: plan gap reported: PLAN GAP: outside ownership: app/messaging/src/tests/template_registry.rs
The fixed VALUES list at template_registry.rs:10 lacks job_type, town and fee, which the new templates pick_notice_email and pick_notice_email_free need. Test tests::template_registry::every_kind_has_both_languages_and_begins_ask_hava fails with MissingValue { id: "pick_notice_email", name: "job_type" }. The file is owned by T026, T386 and T421, not T994. A reviewer confirmed it (GAP-CONFIRMED). Smallest plan change: let T994 add ("job_type","Plumbing"), ("town","Lake Havasu City"), ("fee","75") to VALUES, nothing else.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T994 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T545: over budget: Worker hit budget stop with 3 local commits (8f81d3dc5c, 96d1d8b79d, 69888c4ec4). Open PLAN GAPs: (1) tests/integration/tests/guarded_enqueue.rs:374 the_chat_exemption_keeps_the_old_chat_texts expects open_verified to queue the consent text; owned by T535 (D-6594); smallest change: T545 co-owns that one test (expect zero homeowner outbox rows and one web_chat record). (2) app/server/tests/web_chat_after_code.rs:394 and :450: td_int_43_the_chat_answer_lands_on_her_vault_contact and td_ai_30_a_stated_name_is_removed_from_a_later_turn fail because page dispatch no longer saves a later free-text m; split the task or fix the plan, then run `python3 -m runner --requeue T545 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T994 (since 2026-12-05T21:44:11Z, no attempt used; a plan change fixes it): outside ownership: app/messaging/src/tests/template_registry.rs
- Strict plan check red: 19 problem(s) on tasks still to run (+405 on DONE tasks); first: T222: stored context_pct 9% but it measures 13%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T545 | intake (harness): the chat-run web request runs on web dispa | BLOCKED | 1 | 47 min | 22:08Z | Worker hit budget stop with 3 local commits (8f81d3dc5c, 96d1d8b79d, 69888c4ec4). Open PLAN GAPs: (1) tests/integration/ |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 1 | 21 min | 21:44Z | PLAN GAP: outside ownership: app/messaging/src/tests/template_registry.rs / The fixed VALUES list at template_registry.r |
| T760 | intake: an ALSO job opened before the ZIP gets its coverage  | done | 1 | 66 min | 21:41Z |  |
| T878 | intake: the web chat asks once how to send quote updates (Em | done | 2 | 59 min | 20:30Z | Budget stop after the fix round. Head 95ec4ded65 adds tests for the branches review 1 found untested (Text/Both while li |
| T736 | intake: a later text in an open request joins her job or ope | done | 1 | 116 min | 19:55Z |  |
| T878 | intake: the web chat asks once how to send quote updates (Em | BLOCKED | 1 | 37 min | 18:32Z |  |
| T892 | intake: the web update choice's storage: step 11a's once-per | done | 1 | 60 min | 16:44Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | done | 2 | 3 h 7 min | 12:32Z | Reviewer after findings round (head e96695c14864e1b8304307467154940ee91a17ba): FINDINGS. Privacy, INT-038: app/site/src/ |
| T719 | intake: a request with no job yet gets INT-019's no-reply wa | done | 1 | 115 min | 10:19Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | QUEUED | 1 | 46 min | 09:12Z |  |
| T860 | intake and site: the card on the chat page (step 12); the ti | done | 3 | 2 h 28 min | 07:18Z | PLAN GAP: outside ownership: app/messaging/src/update_emails.rs / T860 must add ("cards_out_web", Shape::Capped) to UPDA |
| T860 | intake and site: the card on the chat page (step 12); the ti | BLOCKED | 2 | 3 min | 03:28Z |  |
| T860 | intake and site: the card on the chat page (step 12); the ti | QUEUED | 1 | 113 min | 03:15Z |  |
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | done | 4 | 63 min | 00:34Z | Budget stop latched; runner smoke red on 867f7b898050: askhava-site lib test failed to compile: "error: queries overflow |
| T538 | runner (harness): a plan change's retype reaches kit-state,  | done | 1 | 54 min | 23:27Z |  |
| T997 | test: the remaining step-9 photo upload vectors over HTTP (T | done | 1 | 59 min | 23:23Z |  |
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | BLOCKED | 3 | 94 min | 22:38Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 449 of 736 (61.0%) · partial 279 · unstarted 8
**Tasks merged (throughput only):** 796 of 933

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 10 | 16 | 3 | 29 |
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
| quotes-pick | 30 | 26 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 28 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-05T22:10:54Z (week)): week: 32.0M used, 162.0M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-20T19:01:33Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 439 of 468 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T876 (lease until 2026-12-06T01:30:55Z)

## Last usage reading
- {"task": "T545", "at": "2026-12-05T22:08:52Z", "input_tokens": 228, "cache_creation_input_tokens": 182328, "output_tokens": 52179, "cache_read_input_tokens": 14224913}
