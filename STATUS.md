# Ask Hava build status

Updated 2026-12-14T23:36:35Z by runner 3c2d10e442c1 (actions).

**Building: T985 in progress since 21:28Z; 881 of 987 done; week 52% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 881 of 987 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 2: T985 claimed 21:28Z, lease until 01:00Z
- **Week:** 52% used, 91.6M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 23:35Z, 0 min before this update
- **Keeper:** last ran 23:01Z, next wake 01:03Z

## Needs attention
- BLOCKED T299: over budget: Reviewer (head 2062749942cc5dc7b32e1dcbf391bf84e4d2e13e) FINDINGS:
1. app/intake/src/order_dispatch.rs:219-244 ai_answer runs step 5 in a new transaction without the guard reply_step uses (place.waiting_safe || !may_queue(tx, conversation, TextKind::Request)); other out-of-webhook entries (ask_open_again :1259, entry :1484, timer_next :3393) check it. A 911 hold set between hand-off and backstop/turn still gets trade_ask queued (INT-005). Fix: add the guard after the lock, leave marker unclaimed or claim with nothing sent; add a test with a hold set before the backstop runs.
2. tests/integrati; split the task or fix the plan, then run `python3 -m runner --requeue T299 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T394: Reviewer 3 on head 3c2d10e442c17de8059535f8a5f795ff5357ddb4: app/ai/src/writing.rs:443 is_invisible misses U+1D159, U+16FE4 and private-use characters (U+E000-F8FF, U+F0000-FFFFD, U+100000-10FFFD), so a reply made only of them is Written for all four kinds. app/ai/src/tests/writing.rs:36 FILLERS does not cover these. Fix: add them to is_invisible and FILLERS.
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T685: over budget: Budget stop after the fix round. Reviewer finding (BIZ-051: monthly missed-cards email reached businesses that left) was fixed in d415ac91dc: missed_cards_email_on now false for status removed, set_missed_cards_email refuses a left business, new test td_biz_57_a_business_that_left_last_month_gets_none, D-7263, regenerated two .sqlx queries. Only cargo fmt --check and cargo check -p askhava-businesses ran on the fix. Still to run: cargo clippy --workspace --all-targets -- -D warnings; cargo test -p askhava-businesses and -p askhava-picks; cargo test -p askhava-integration --test missed_cards_em; split the task or fix the plan, then run `python3 -m runner --requeue T685 --plan-fix D-### --reason "..."` (D-6028)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 15 problem(s) on tasks still to run (+105 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | BLOCKED | 3 | 55 min | 23:36Z | Reviewer 2 on head cfa76cfad0ad5e1e48ec0e94ff077298bf53bdc2: app/ai/src/writing.rs:274 (text_from_reply) and :359-360 (c |
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | QUEUED | 2 | 52 min | 22:29Z |  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 2 | 55 min | 22:19Z | Reviewer (head 2062749942cc5dc7b32e1dcbf391bf84e4d2e13e) FINDINGS: / 1. app/intake/src/order_dispatch.rs:219-244 ai_answ |
| T685 | businesses, quotes and picks: the monthly missed-cards email | BLOCKED | 1 | 43 min | 22:11Z | Budget stop after the fix round. Reviewer finding (BIZ-051: monthly missed-cards email reached businesses that left) was |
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
**Tasks merged (throughput only):** 881 of 987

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
- Pacing (session_reading 2026-12-14T22:30:23Z (week)): week: 102.4M used, 91.6M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-28T14:07:35Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 13 of 123 done
- stage 7: 0 of 2 done
- stage checkpoint: 2 of 4 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T985 (lease until 2026-12-15T01:00:29Z)

## Last usage reading
- {"task": "T394", "at": "2026-12-14T23:36:34Z", "output_tokens": 86299, "cache_creation_input_tokens": 275377, "input_tokens": 228, "cache_read_input_tokens": 9114219}
