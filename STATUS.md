# Ask Hava build status

Updated 2026-12-15T02:40:07Z by runner b7cf05e578fa (actions).

**Idle since 02:39Z; 882 of 987 done; week 60% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 882 of 987 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 02:39Z (no task in progress)
- **Week:** 60% used, 84.8M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 02:25Z, 14 min before this update
- **Keeper:** last ran 02:24Z, next wake 05:03Z

## Needs attention
- BLOCKED T299: Reviewer 2 (head f5ad6071a75eca12733760d4b07b5fe879fb0d20) FINDINGS:
F1 (correctness, INT-005): after a 911 hold the trade step can be lost, against D-7274. D-7274 and app/intake/NOTES.md say a backstop after the hold asks the bank trade_ask; true only if SAFE arrives within 30 s because the backstop runs once. Case: ZIP text reaches step 5 with no trade read and is handed off; before the turn applies a 911 text sets the hold; the turn returns None and purges; the backstop runs at ~30 s during the hold, ai_answer returns None, the task finishes, marker stays unclaimed. After SAFE, reply_step (order_dispatch.rs:830) calls ask_open_again -> open_question_again (:2094-2097); with no trade and asked(TRADE_ASK)==0 it returns nothing, so the step is lost. Second case: trade_ask already asked once and SAFE within 30 s gives the question twice (SAFE re-sends, backstop ask_trade sends again). Smaller gap: ai_answer's early return during the hold skips request_wait::schedule that reply_step calls on a hold (:824-826). No test sends SAFE after the hold. Fixes: backstop returns a retry error or re-enqueues while waiting_safe; or open_question_again treats an unclaimed ai_turn marker like an asked trade_ask. Needs a test (hold, backstop during hold, SAFE, exactly one trade_ask) and D-7274 prose change.
Previous findings 1-3 verified fixed. Worker report: ai_wiring 11 pass, prehandin green.
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 14 problem(s) on tasks still to run (+98 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T685 | businesses, quotes and picks: the monthly missed-cards email | MERGE_PENDING | 2 | 2 h 14 min | 02:39Z | Budget stop after the fix round. Reviewer finding (BIZ-051: monthly missed-cards email reached businesses that left) was |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | MERGE_PENDING | 4 | 94 min | 02:02Z | Reviewer 2 on head cfa76cfad0ad5e1e48ec0e94ff077298bf53bdc2: app/ai/src/writing.rs:274 (text_from_reply) and :359-360 (c |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 3 | 83 min | 01:43Z | Reviewer (head 2062749942cc5dc7b32e1dcbf391bf84e4d2e13e) FINDINGS: / 1. app/intake/src/order_dispatch.rs:219-244 ai_answ |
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
- Pacing (session_reading 2026-12-14T23:37:30Z (week)): week: 109.2M used, 84.8M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-28T15:55:13Z.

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
- {"task": "T685", "at": "2026-12-15T02:39:15Z", "cache_creation_input_tokens": 203461, "output_tokens": 37005, "cache_read_input_tokens": 2694326, "input_tokens": 160}
