# Ask Hava build status

Updated 2026-12-07T09:30:41Z by runner a2ceee955925 (actions).

**Idle since 08:39Z; 809 of 954 done; week 29% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 809 of 954 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 08:39Z (no task in progress)
- **Week:** 29% used, 136.3M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 09:06Z, 23 min before this update
- **Keeper:** last ran 09:06Z, next wake 09:26Z

## Needs attention
- BLOCKED T119: Ci: failure; E2e: failure; Ally: failure
E2e failed at step: The journeys (npx playwright test tests/e2e)
{"timestamp":"2026-12-07T08:06:32.860621Z","level":"INFO","message":"task run","task":5264,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T08:06:32.861266Z","level":"INFO","message":"task run","task":5263,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T08:06:32.862168Z","level":"INFO","message":"task run","task":5265,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T08:06:32.863257Z","level":"INFO","message":"task run","task":5266,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T08:06:32.866973Z","level":"INFO","message":"task run","task":5259,"kind":"jobs.homeowner_text","outcome":"Ok(Done)","target":"askhava_core::tasks"}
{"timestamp":"2026-12-07T08:06:33.071694Z","level":"INFO","message":"task run","task":5267,"kind":"ops.offdb_stream","outcome":"Ok(Done)","target":"askhava_core::tasks"}
  ✘  292 [late] › tests/e2e/j4_outage.spec.ts:10:1 › J4 TD-TXT-15: Twilio refusing and suspended, Stripe unreachable, the AI down, recovery and the closing checks (2.0m)
##[error]  1) [late] › tests/e2e/j4_outage.spec.ts:10:1 › J4 TD-TXT-15: Twilio refusing and suspended, Stripe unreachable, the AI down, recovery and the closing checks 
Ally failed at step: The accessi
- BLOCKED T823: Reviewer after the findings round (head 04dc53de7d61096c8c1d79bdc0cb94b73e56c241) still FINDINGS: app/intake/src/rules.rs NOT_STREET list and has_street (about lines 438 to 640): some time/note phrasings still pass as an address when a word is capitalised or a second word is added. "sharp", "anytime", "asap", "works", "whenever", "urgente", "ya" are not on NOT_STREET. Accepted: "Zelda 5 anytime works", "Zelda 6 sharp works", "Zelda 5 Sharp", "Zelda 5 Anytime", "Zelda 5 ASAP", "Zelda 5 Whenever", "Zelda 5 Urgente", "Zelda 5 urgente ya", "Zelda 5 Cualquier Hora", "Zelda 2 Bathrooms", "Zelda 2 Baños", "Zelda 2 People", "Zelda 3 Toilets". Fix: add those words (plus people, bathroom(s), banos, toilet(s), bedroom(s), cualquier, hora(s)) to NOT_STREET after checking none is a common local street name, and add the replies to the refused cases in tests/integration/tests/intake_second_miss.rs. Accepted leftover: "Zelda 2 sinks leaking", "Zelda 2 story house". Everything else verified: 17 earlier cases refused, real addresses accepted, intake_second_miss 14 passed.
- BLOCKED T863: Ci: failure; Checks: failure
Checks failed at step: Rust dependency audit (cargo-audit, cargo-deny)
Warning:   unmaintained
Title:     `basic-toml` is unmaintained
Date:      2026-09-26
ID:        RUSTSEC-2026-0374
URL:       https://rustsec.org/advisories/RUSTSEC-2026-0374
Crate:     proc-macro-error2
Version:   2.0.1
Warning:   unmaintained
Title:     proc-macro-error2 is unmaintained
Date:      2026-06-07
ID:        RUSTSEC-2026-0173
URL:       https://rustsec.org/advisories/RUSTSEC-2026-0173
error: 1 vulnerability found!
warning: 2 allowed warnings found
##[error]Process completed with exit code 1.
Ci failed at step: All five jobs passed
Checks: failure, Lint and slow tests: success, Python: success, Coverage: success, E2e: success
##[error]Process completed with exit code 1.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 5 problem(s) on tasks still to run (+36 on DONE tasks); first: T511: measures 68% of the window, over its 65% limit; trim its reads or split it

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T863 | portals and site: the pick code goes by email when texting i | check_failed | 6 | 83 min | 08:39Z | Budget stop after fix round. Head 68400b6afc fixes reviewer finding (route_off_text reads address before per-IP check; C |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | BLOCKED | 4 | 44 min | 08:05Z | Reviewer after the findings round (head 586cd9352c6dacaf8ca527b4da1fc448259fd6f3) still FINDINGS: app/intake/src/rules.r |
| T119 | Journey J4 (vendor outage), with closing checks | check_failed | 5 | 90 min | 07:54Z | Budget stop after the fix round. Head 2352aba4e3 on claude/task/T119-e2e-j4-outage. Reviewer 1 (head 35b5ba0351) finding |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | BLOCKED | 3 | 64 min | 05:43Z |  |
| T863 | portals and site: the pick code goes by email when texting i | check_failed | 5 | 83 min | 05:19Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 4 | 52 min | 04:27Z |  |
| T579 | The pick notice carries the business's text recipients, as t | done | 1 | 58 min | 04:11Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | QUEUED | 2 | 39 min | 03:44Z |  |
| T630 | A web-chat emergency while the homeowner line is paused rais | done | 1 | 116 min | 02:25Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | QUEUED | 1 | 57 min | 02:25Z |  |
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 4 | 117 min | 02:16Z |  |
| T901 | intake (harness): a web chat session that states an age unde | done | 4 | 66 min | 00:43Z | Reviewer 2 (head bb32c016bd34df15c92b303a7d1df1b13df3b843) FINDINGS: privacy, INT-038/PRIV-007. After a 13-17 stop on a  |
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 3 | 59 min | 22:50Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 3 | 36 min | 22:50Z |  |
| T901 | intake (harness): a web chat session that states an age unde | BLOCKED | 3 | 42 min | 22:04Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 452 of 736 (61.4%) · partial 276 · unstarted 8
**Tasks merged (throughput only):** 809 of 954

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 11 | 15 | 3 | 29 |
| businesses | 35 | 22 | 1 | 58 |
| calls | 17 | 8 | 0 | 25 |
| consent | 27 | 8 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 18 | 26 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 27 | 18 | 0 | 45 |
| ops-recovery | 29 | 24 | 1 | 54 |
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
- Pacing (session_reading 2026-12-07T06:11:45Z (week)): week: 57.7M used, 136.3M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-22T14:46:24Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 452 of 475 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T863", "at": "2026-12-07T08:39:36Z", "cache_read_input_tokens": 2788864, "output_tokens": 18875, "cache_creation_input_tokens": 116995, "input_tokens": 110}
