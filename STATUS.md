# Ask Hava build status

Updated 2026-12-15T04:19:49Z by runner 1910952311dd (actions).

**Idle since 04:15Z; 882 of 987 done; week 63% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 882 of 987 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 04:15Z (no task in progress)
- **Week:** 63% used, 72.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 04:19Z, 0 min before this update
- **Keeper:** last ran 04:19Z, next wake 04:39Z

## Needs attention
- BLOCKED T299: Reviewer (head 8e4902c8b52bf5e924b9288951507ccbfcd3d103) FINDINGS:
F1: D-7288's fix is missing. app/intake/src/order_dispatch.rs:868-870 and app/intake/src/ai_turn.rs:358-362, :2093-2096: ai_answer returns Ok(None) on place.waiting_safe without request_wait::schedule (reply_step does, :824-826); backstop run_ai_turn_at returns Ok(()) so the task is never re-run; after SAFE open_question_again sends nothing when asked(TRADE_ASK)==0 and ignores the unclaimed ai_turn.<inbox> marker. Reproduced: held=0 safe_rows=1 tasks=1 after_safe=0 (no trade question after SAFE). Needed: held turn/backstop leaves the step pending and schedules the wait; after SAFE exactly one trade_ask whichever of SAFE path and backstop runs first; ai_wiring.rs gains both cases (also trade_ask asked once, hand-off, hold, SAFE within 30 s must not duplicate).
F2: app/intake/NOTES.md:540 says a backstop after the hold then asks the bank trade_ask; D-7288 (4) requires correcting it once F1 is fixed.
Tests td_ai_24_a_911_hold_before_the_turn/backstop_queues_nothing (ai_wiring.rs:603, :631) never send SAFE.
Minor: app/server/src/ai_client.rs:80-87 key set but no ASKHAVA_ID_SECRET builds no client and logs nothing.
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 13 problem(s) on tasks still to run (+99 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 4 | 54 min | 04:15Z | Reviewer (head 2062749942cc5dc7b32e1dcbf391bf84e4d2e13e) FINDINGS: / 1. app/intake/src/order_dispatch.rs:219-244 ai_answ |
| T685 | businesses, quotes and picks: the monthly missed-cards email | MERGE_PENDING | 2 | 2 h 14 min | 02:39Z | Budget stop after the fix round. Reviewer finding (BIZ-051: monthly missed-cards email reached businesses that left) was |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | MERGE_PENDING | 4 | 94 min | 02:02Z | Reviewer 2 on head cfa76cfad0ad5e1e48ec0e94ff077298bf53bdc2: app/ai/src/writing.rs:274 (text_from_reply) and :359-360 (c |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 3 | 83 min | 01:43Z |  |
| T985 | AI readiness: reject future commercial-terms evidence (O05) | done | 1 | 76 min | 01:04Z |  |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | BLOCKED | 3 | 55 min | 23:36Z |  |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | QUEUED | 2 | 52 min | 22:29Z |  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 2 | 55 min | 22:19Z |  |
| T685 | businesses, quotes and picks: the monthly missed-cards email | BLOCKED | 1 | 43 min | 22:11Z |  |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | BLOCKED | 1 | 68 min | 20:09Z |  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 1 | 38 min | 18:21Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | done | 4 | 104 min | 12:08Z | Budget stop with reviewer FINDINGS on head d27e24185f94ecfb6e3df59a4e491a412210d6fb. / 1. app/ai/src/tests/budget.rs:125 |
| T511 | docs/test-design.md: shared preambles compacted, entries and | proof_missing | 1 | 30 min | 09:01Z |  |
| T124 | Harness: task IDs take three or four digits, and T511 gets a | done | 1 | 52 min | 07:34Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | BLOCKED | 3 | 55 min | 06:26Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | QUEUED | 2 | 3 h 3 min | 04:40Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 489 of 736 (66.4%) · partial 242 · unstarted 5
**Tasks merged (throughput only):** 882 of 987

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 13 | 15 | 1 | 29 |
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
| privacy | 10 | 21 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 32 | 24 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 27 | 26 | 2 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 30 | 0 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-15T02:49:14Z (week)): week: 122.0M used, 72.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-28T19:27:00Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 14 of 123 done
- stage 7: 0 of 2 done
- stage checkpoint: 2 of 4 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T299", "at": "2026-12-15T04:15:48Z", "input_tokens": 148, "output_tokens": 29974, "cache_creation_input_tokens": 173947, "cache_read_input_tokens": 2834301}
