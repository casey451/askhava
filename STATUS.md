# Ask Hava build status

Updated 2026-12-14T20:11:13Z by runner b02422d4e46b (actions).

**Building: T985 in progress since 17:53Z; 881 of 987 done; week 45% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 881 of 987 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 1: T985 claimed 17:53Z, lease until 21:30Z; lane 2: T685 claimed 17:51Z, lease until 21:42Z
- **Week:** 45% used, 110.5M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 20:10Z, 0 min before this update
- **Keeper:** last ran 20:11Z, next wake 21:33Z

## Needs attention
- BLOCKED T299: over budget: T299 worker stopped at budget: stop. Commits 78963abc4b (work) and 8a274907dd (pii sentinel fix) on claude/task/T299-ai-intake-wiring. ai_wiring tests: 10 pass; fmt and clippy clean; check_code_docs 0 problems. NOT run after the sentinel fix: bash scripts/prehandin.sh and --ally; existing inbound-route, web-chat and ai_budget suites. Diff about 1240 lines against the 600-line budget (test file 604 lines). No review done.; split the task or fix the plan, then run `python3 -m runner --requeue T299 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T394: plan gap reported: PLAN GAP: outside ownership: tests/security/tests/startup_and_supply.rs
Runner smoke on 0bb882464f8e red: td_sec_05_every_route_input_refuses_unknown_fields: app/ai/src/writing.rs writing_schema and text_from_reply (serde_json::from_str, lines 175 and 234) are not in CLASSIFIED. Fix: add rows `ai-output ai/src/writing.rs text_from_reply` and `embedded ai/src/writing.rs writing_schema` next to the schemas.rs rows (startup_and_supply.rs:61,64), with a decisions.md entry. File is owned by T121; T394 scope and shared paths do not include it. Reviewer confirmed with evidence.; the last pre-hand-in ; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T394 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T394 (since 2026-12-14T20:09:17Z, no attempt used; a plan change fixes it): outside ownership: tests/security/tests/startup_and_supply.rs
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 13 problem(s) on tasks still to run (+98 on DONE tasks); first: T507: stored context_pct 40% but it measures 44%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T394 | ai (harness): the AI writing calls' instructions, schemas, g | BLOCKED | 1 | 68 min | 20:09Z | PLAN GAP: outside ownership: tests/security/tests/startup_and_supply.rs / Runner smoke on 0bb882464f8e red: td_sec_05_ev |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 1 | 38 min | 18:21Z | T299 worker stopped at budget: stop. Commits 78963abc4b (work) and 8a274907dd (pii sentinel fix) on claude/task/T299-ai- |
| T236 | AI-call budgets per conversation and per job, and no AI call | done | 4 | 104 min | 12:08Z | Budget stop with reviewer FINDINGS on head d27e24185f94ecfb6e3df59a4e491a412210d6fb. / 1. app/ai/src/tests/budget.rs:125 |
| T511 | docs/test-design.md: shared preambles compacted, entries and | proof_missing | 1 | 30 min | 09:01Z |  |
| T124 | Harness: task IDs take three or four digits, and T511 gets a | done | 1 | 52 min | 07:34Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | BLOCKED | 3 | 55 min | 06:26Z |  |
| T236 | AI-call budgets per conversation and per job, and no AI call | QUEUED | 2 | 3 h 3 min | 04:40Z |  |
| T513 | docs/brains guides compacted, part 1: README, accessibility, | done | 4 | 36 min | 22:15Z | review_missing on 77f3c9942f20 (D-3728): not proven reviewed or worker-made / (b) ed7e082922eb T513 review: restore who  |
| T978 | Intake: carrier-only text pick provenance (W08) | done | 1 | 71 min | 21:20Z |  |
| T508 | Crate notes compacted: intake (D-3856) | done | 2 | 74 min | 20:25Z | Reviewer 2 on head 028d9909dd4b09a0a67f1013d133ac189ebf39d7: FINDINGS. In-place trims dropped facts held by no other lin |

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
- Pacing (session_reading 2026-12-14T14:32:42Z (week)): week: 83.5M used, 110.5M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-28T10:19:04Z.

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
- T985 (lease until 2026-12-14T21:30:45Z)
- lane 2: T685 (lease until 2026-12-14T21:42:45Z)

## Last usage reading
- {"task": "T394", "at": "2026-12-14T20:09:17Z", "cache_read_input_tokens": 7977522, "cache_creation_input_tokens": 268933, "input_tokens": 174, "output_tokens": 74246}
