# Ask Hava build status

Updated 2026-12-06T23:13:43Z by runner ca78aeb81142 (manual).

**Idle since 22:50Z; 806 of 945 done; week 25% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 806 of 945 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 22:50Z (no task in progress)
- **Week:** 25% used, 144.7M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 22:55Z, 18 min before this update
- **Keeper:** last ran 22:54Z, next wake 23:14Z

## Needs attention
- BLOCKED T119: plan gap reported: PLAN GAP: app/server/src/inbound_text.rs:675 (paused_emergency is called only from the inbound-text path at :622, :998, :1004; the web-chat path in app/intake/src/web_dispatch.rs never calls it or show_banner, and T119 owns neither file) contradicts docs/spec/messaging.md:28 (TXT-024: critical alert and site banner in the web chat while texting is off or suspended). Evidence: j4_outage.spec.ts --no-deps fails at j4.ts safety() critical-alert count (Expected >0, Received 0) and the WEB-007 banner check; step 4 sparks check hits the same gap. Reviewer (agent ae8be5906593a15e9) CONFIRMED. Smalles; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T119 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T863: over budget: Budget stop after fix round. Head 68400b6afc fixes reviewer finding (route_off_text reads address before per-IP check; CAPPED keeps form in email mode; 2 new tests, pick_code_by_email 16/16, fmt and clippy clean). Not run: cargo test -p askhava-portals, -p askhava-picks, other integration files using askhava_portals, scripts/prehandin.sh (plain and --ally). New head not re-reviewed. Earlier note: first worker's prehandin green but coverage step timed out and Ally skipped. Possible runner smoke DB holds attempt 1's migration 0222 (checksum mismatch 'migration 222 previously applied but modified; split the task or fix the plan, then run `python3 -m runner --requeue T863 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 11 problem(s) on tasks still to run (+409 on DONE tasks); first: T508: measures 53% of the window, over its 45% limit; trim its reads or split it

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 3 | 59 min | 22:50Z | Budget stop after fix round. Head 68400b6afc fixes reviewer finding (route_off_text reads address before per-IP check; C |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 3 | 36 min | 22:50Z | PLAN GAP: app/server/src/inbound_text.rs:675 (paused_emergency is called only from the inbound-text path at :622, :998,  |
| T901 | intake (harness): a web chat session that states an age unde | BLOCKED | 3 | 42 min | 22:04Z | Reviewer 2 (head bb32c016bd34df15c92b303a7d1df1b13df3b843) FINDINGS: privacy, INT-038/PRIV-007. After a 13-17 stop on a  |
| T863 | portals and site: the pick code goes by email when texting i | QUEUED | 2 | 102 min | 21:41Z |  |
| T567 | Confirm press records the FEE-015 authorization for a busine | done | 2 | 100 min | 21:23Z | PLAN GAP: outside ownership: tests/e2e/j3.ts / Reviewer-confirmed (head b46b46749d4f59ce95b210ddc8c2c339be112eb9): J3 st |
| T901 | intake (harness): a web chat session that states an age unde | QUEUED | 2 | 89 min | 21:08Z |  |
| T863 | portals and site: the pick code goes by email when texting i | QUEUED | 1 | 97 min | 19:46Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 2 | 41 min | 17:23Z |  |
| T567 | Confirm press records the FEE-015 authorization for a busine | BLOCKED | 1 | 39 min | 17:14Z |  |
| T568 | A quote-page pick sends the homeowner the PICK-045 Done text | BLOCKED | 1 | 6 min | 16:06Z | PLAN GAP: outside ownership: app/messaging/templates/en.json, app/messaging/templates/es.json, app/messaging/src/update_ |
| T539 | site (harness): mount `POST /request/photos` behind its guar | done | 1 | 88 min | 15:50Z |  |
| T535 | intake (harness): the chat-only consent exemption goes (T801 | done | 1 | 72 min | 15:29Z |  |
| T901 | intake (harness): a web chat session that states an age unde | BLOCKED | 1 | 67 min | 15:21Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 452 of 736 (61.4%) · partial 276 · unstarted 8
**Tasks merged (throughput only):** 806 of 945

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 11 | 15 | 3 | 29 |
| businesses | 36 | 21 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 23 | 12 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 18 | 26 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 28 | 17 | 0 | 45 |
| ops-recovery | 30 | 23 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 28 | 28 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 28 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-06T22:06:33Z (week)): week: 49.3M used, 144.7M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-21T20:44:48Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 449 of 472 done
- stage 6: 0 of 114 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T863", "at": "2026-12-06T22:50:46Z", "input_tokens": 265, "cache_creation_input_tokens": 270373, "output_tokens": 64706, "cache_read_input_tokens": 9595330}
