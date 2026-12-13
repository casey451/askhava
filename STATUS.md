# Ask Hava build status

Updated 2026-12-13T05:40:49Z by runner 5ffaaa7fe8e7 (actions).

**Idle since 05:40Z; 869 of 983 done; week 27% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 869 of 983 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 05:40Z (no task in progress)
- **Week:** 27% used, 140.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 05:40Z, 0 min before this update
- **Keeper:** last ran 05:39Z, next wake 08:40Z

## Needs attention
- BLOCKED T499: Reviewer after the findings round (head 5ffaaa7fe8e7fbfcfff27f93ef10621380bbe1ec) FINDINGS:
F1: scripts/check_doc_compaction.py:144 (target_range, used by check_file at :202): a target may point into the map file itself, or anywhere under docs/reviews/doc-maps/. A removed line's facts can be "kept" only in the map's left list, which the check otherwise ignores, so the fact disappears from every upkeep doc and the check still passes. Reproduced: docs/a.md had "Never text before 8 a.m. (MSG-014)." at base, deleted it; the map entry targeted docs/reviews/doc-maps/m.json:5 holding the same text in a left item; script printed 0 problem(s), exit 0. Fix: make target_range (or check_file) reject any target whose path starts with MAP_DIR, and add a failing test case.
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T976 (since 2026-12-13T05:15:08Z, no attempt used; a plan change fixes it): T976: dependency T975 is DONE but its owned file migrations/0226_intake_web_chat_challenge.sql is not on main; T976: dependency T975 is DONE but its owned file tests/integration/tests/webchat_w01_identity_race.rs is not on main; T976: dependency T975 is DONE but its owned file tests/integration/tests/webchat_w02_try_reservation.rs is not on main; T976: dependency T975 is DONE but its owned file tests/integration/tests/webchat_w03_challenge_lifecycle.rs is not on main
- Strict plan check red: 15 problem(s) on tasks still to run (+79 on DONE tasks); first: T499: stored context_pct 14% but it measures 22%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 3 | 24 min | 05:40Z | Reviewer after the findings round (head be53b5a0535eec6941ed385ed8b9a217bb0cc241) FINDINGS: / F1: scripts/check_doc_comp |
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
**Tasks merged (throughput only):** 869 of 983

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
- Pacing (session_reading 2026-12-13T04:37:07Z (week)): week: 54.0M used, 140.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-26T17:04:15Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 2 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 1 of 2 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T499", "at": "2026-12-13T05:40:04Z", "cache_creation_input_tokens": 187654, "output_tokens": 60775, "input_tokens": 124, "cache_read_input_tokens": 2830981}
