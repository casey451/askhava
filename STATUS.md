# Ask Hava build status

Updated 2026-12-13T12:16:43Z by runner 061d83a73579 (actions).

**Idle since 12:15Z; 871 of 983 done; week 31% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 871 of 983 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 12:15Z (no task in progress)
- **Week:** 31% used, 136.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 11:20Z, 56 min before this update
- **Keeper:** last ran 11:08Z, next wake 11:28Z

## Needs attention
- BLOCKED T499: Reviewer after the findings round (head 84ddb8636544f31030cabfd47658625f86c95124) FINDINGS:
F1: scripts/check_doc_compaction.py:56 and :214: the lookbehind (?<![A-Z]-) only works when the ID pattern on line 54 caught the ID; with no word boundary before the capital (PostgreSQL-16, iOS-17, macOS-14) the number is in no token. Counterexample: docs/a.md "Runs on PostgreSQL-16 only." moved to docs/b.md:2 as "Runs on PostgreSQL-15 only." prints ok, exit 0. Fix: drop a number match only when its span lies inside an ID match from line 54, as done for paths; add a PostgreSQL-16 to PostgreSQL-15 test.
F2: scripts/check_doc_compaction.py:227: keyword tokens (never/not/no/only/before/after) are still extracted from inside paths; found() rejects them because a / sits beside them. "Read docs/spec/before-launch.md first." reworded to "First read docs/spec/before-launch.md." fails with ['before']. Fix: apply the same in-path span filter to keyword matches.
F3: scripts/check_doc_compaction.py:381 and :393-396: on main, when HEAD^1 cannot be read, ci_base returns None and the step prints "no map changed; skipped" and exits 0 (a missing result counted as passed). Fix: deepen history, then fail with an error instead of skipping.
Note: line budget is at the 800 cap (owned lines 800); fixes need compaction elsewhere.
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T977 (since 2026-12-13T12:15:55Z, no attempt used; a plan change fixes it): T977: dependency T980 is DONE but its owned file tests/integration/tests/webchat_w06_field_limits.rs is not on main
- Strict plan check red: 14 problem(s) on tasks still to run (+81 on DONE tasks); first: T508: stored context_pct 25% but it measures 29%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T980 | Web chat: bounded form fields and transcript (W06) | done | 2 | 59 min | 10:50Z | Reviewer after fix round, head ee956eb4809e9d1f1497064962bae188b47c0db2, FINDINGS: / 1. app/site/src/chat.rs:558-559 box |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 5 | 26 min | 09:47Z | Reviewer after the findings round (head be53b5a0535eec6941ed385ed8b9a217bb0cc241) FINDINGS: / F1: scripts/check_doc_comp |
| T980 | Web chat: bounded form fields and transcript (W06) | QUEUED | 1 | 42 min | 09:35Z |  |
| T976 | Web chat: browser ownership and pre-code admission (W04–W05) | done | 1 | 101 min | 07:31Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 4 | 31 min | 06:41Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 3 | 24 min | 05:40Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | QUEUED | 2 | 27 min | 04:36Z |  |
| T975 | Web chat: atomic identity and code challenge lifecycle (W01– | done | 1 | 2 h 0 min | 04:04Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | QUEUED | 1 | 24 min | 03:57Z |  |
| T498 | Documentation efficiency audit: inventory, measure and plan  | done | 1 | 55 min | 03:06Z |  |
| T620 | validate_tasks (harness): a named list of Phase 2 tasks may  | done | 1 | 52 min | 23:39Z |  |
| T126 | Stage 5 cleanup: dead code, duplicates, docs up to date (end | proof_missing | 2 | 62 min | 18:16Z | runner smoke red on 212ab420a3d7 (bash scripts/smoke.sh, D-3530): / test td_ai_32_a_bad_field_keeps_the_values ... ok /  |
| T126 | Stage 5 cleanup: dead code, duplicates, docs up to date (end | QUEUED | 1 | 53 min | 17:04Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | done | 4 | 44 min | 15:46Z | review_missing on a36e7c18ccd9 (D-3728): not proven reviewed or worker-made / (b) 85cca0286b81 T125 review: P3-06 names  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | BLOCKED | 3 | 14 min | 13:14Z |  |
| T125 | Fresh Opus audit, part 3 of 3 and summary: portals, server,  | QUEUED | 2 | 13 min | 12:57Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 489 of 736 (66.4%) · partial 240 · unstarted 7
**Tasks merged (throughput only):** 871 of 983

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 14 | 12 | 3 | 29 |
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
| terms | 34 | 1 | 0 | 35 |
| website | 30 | 0 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-13T09:48:11Z (week)): week: 58.0M used, 136.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-26T21:45:01Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 4 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 1 of 2 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T980", "at": "2026-12-13T10:50:21Z", "output_tokens": 14528, "cache_creation_input_tokens": 83795, "cache_read_input_tokens": 1405381, "input_tokens": 69}
