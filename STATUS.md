# Ask Hava build status

Updated 2026-12-15T20:56:35Z by runner ad4bc0885e4f (actions).

**Idle since 20:43Z; 887 of 988 done; week 80% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 887 of 988 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 20:43Z (no task in progress)
- **Week:** 80% used, 40.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 20:47Z, 8 min before this update
- **Keeper:** last ran 20:47Z, next wake 21:07Z

## Needs attention
- BLOCKED T299: review_missing on b9700e6bc4ad (D-3728): not proven reviewed or worker-made
(b) 8e4902c8b52b T299 fix round: TD-AI-24 consent case in its own request with a control (review F1, D-7273): no --worker-agent transcript holds Git's `[claude/task/T299-ai-intake-wiring <abbrev>]` line for it
(b) c1147920b853 T299 fix round: TD-AI-24 case for a 911 hold set before the backstop (review F1, D-7285 (a)): no --worker-agent transcript holds Git's `[claude/task/T299-ai-intake-wiring <abbrev>]` line for it
(b) 478985cd9fcf Merge main into claude/task/T299-ai-intake-wiring for the next attempt (D-583): no --worker-agent transcript holds Git's `[claude/task/T299-ai-intake-wiring <abbrev>]` line for it
(b) f5ad6071a75e T299 fix round: purge held words on every turn outcome (D-7274), shared_ai doc order, server guide line: no --worker-agent transcript holds Git's `[claude/task/T299-ai-intake-wiring <abbrev>]` line for it
(b) c0aed91213c0 T299: D-7272, D-7273, architecture, crate guides and notes for the AI turn: no --worker-agent transcript holds Git's `[claude/task/T299-ai-intake-wiring <abbrev>]` line for it
(b) 50a264308542 T299: TD-AI-24 and TD-AI-25 text-path cases through the inbound route and the stand-in: no --worker-agent transcript holds Git's `[claude/task/T299-ai-intake-wiring <abbrev>]` line for it
(b) 67a51086cd6f T299: AI client built once per process and the text path's AI turn after the commit: no --worker-agent transcript holds Git's `[claude/task/T299-ai-intake-wiring <abbrev>]` line for it
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1005 (since 2026-12-15T20:56:31Z, no attempt used; a plan change fixes it): T1005: kit/runner_log.jsonl is named by D-1178, but no task owns it and it does not exist
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 14 problem(s) on tasks still to run (+103 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 5 | 49 min | 20:43Z | Reviewer (head 2062749942cc5dc7b32e1dcbf391bf84e4d2e13e) FINDINGS: / 1. app/intake/src/order_dispatch.rs:219-244 ai_answ |
| T1001 | validate_tasks (harness): T1000 joins the before-accounts li | done | 1 | 43 min | 13:13Z |  |
| T632 | privacy and messaging: a send-time reader of her conversatio | done | 1 | 64 min | 11:19Z |  |
| T537 | messaging: the owner-reply email notice (D-6594) | done | 1 | 76 min | 08:55Z |  |
| T685 | businesses, quotes and picks: the monthly missed-cards email | done | 3 | 72 min | 06:20Z | Ally: failure / Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing) /  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 4 | 54 min | 04:15Z |  |
| T685 | businesses, quotes and picks: the monthly missed-cards email | check_failed | 2 | 2 h 14 min | 02:39Z |  |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | done | 4 | 94 min | 02:02Z | Reviewer 2 on head cfa76cfad0ad5e1e48ec0e94ff077298bf53bdc2: app/ai/src/writing.rs:274 (text_from_reply) and :359-360 (c |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 3 | 83 min | 01:43Z |  |
| T985 | AI readiness: reject future commercial-terms evidence (O05) | done | 1 | 76 min | 01:04Z |  |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | BLOCKED | 3 | 55 min | 23:36Z |  |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | QUEUED | 2 | 52 min | 22:29Z |  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 2 | 55 min | 22:19Z |  |
| T685 | businesses, quotes and picks: the monthly missed-cards email | BLOCKED | 1 | 43 min | 22:11Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 491 of 736 (66.7%) · partial 240 · unstarted 5
**Tasks merged (throughput only):** 887 of 988

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 15 | 13 | 1 | 29 |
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
- Pacing (session_reading 2026-12-15T19:03:28Z (week)): week: 154.0M used, 40.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-29T08:38:56Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 510 done
- stage 6: 18 of 123 done
- stage 7: 0 of 2 done
- stage checkpoint: 3 of 4 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T299", "at": "2026-12-15T20:43:34Z", "cache_read_input_tokens": 6998144, "cache_creation_input_tokens": 199580, "input_tokens": 169, "output_tokens": 40867}
