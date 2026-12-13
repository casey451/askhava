# Ask Hava build status

Updated 2026-12-13T08:55:52Z by runner 7b4216cf65f7 (actions).

**Building: T980 in progress since 08:53Z; 870 of 983 done; week 29% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 870 of 983 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 1: T980 claimed 08:53Z, lease until 11:53Z
- **Week:** 29% used, 138.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 08:55Z, 0 min before this update
- **Keeper:** last ran 08:21Z, next wake 14:01Z

## Needs attention
- BLOCKED T499: Reviewer after the findings round (head 10e14b9352fddc49e5474b9ac248da644e7031aa) FINDINGS:
F1: scripts/check_doc_compaction.py:154-155 a symlink lets a removed fact pass (D-7190 e). The guard tests the path as written with path.startswith(NO_TARGET) and resolves symlinks only to compare against the map being checked. A committed directory symlink docs/notes -> handoff/drafts with target docs/notes/x.md:1 gives exit 0; a file symlink docs/kept.md -> reviews/doc-maps/other.json with target docs/kept.md:1 also passes. Fix: resolve the target and test it relative to the repo root against NO_TARGET, or reject a target with a symlink in its path; add both cases to the test at tests/test_check_doc_compaction.py:209.
F2: scripts/check_doc_compaction.py:268-272 a byte-identical move whose citations point at the new path always fails. For a citation of the new path in moves (e.g. app/jobs/GUIDE.md:1) the base text is read from the new path, which does not exist at the base, so the check reports "changed since the base". Reproduced with map moves {app/jobs/CLAUDE.md: app/jobs/GUIDE.md}. Fix: for a citation of a move's new path, read the base text from the matching old path; add a passing test.
Previously fixed and verified: F1 (symbolic base), F2 (misspelled path), D-7190 e path normalization (commit 10e14b9352).
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 14 problem(s) on tasks still to run (+81 on DONE tasks); first: T508: stored context_pct 25% but it measures 29%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T976 | Web chat: browser ownership and pre-code admission (W04–W05) | done | 1 | 101 min | 07:31Z |  |
| T499 | Docs tooling (harness): lossless compaction check and writin | BLOCKED | 4 | 31 min | 06:41Z | Reviewer after the findings round (head be53b5a0535eec6941ed385ed8b9a217bb0cc241) FINDINGS: / F1: scripts/check_doc_comp |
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
**Tasks merged (throughput only):** 870 of 983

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
- Pacing (session_reading 2026-12-13T08:20:52Z (week)): week: 56.0M used, 138.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-26T20:35:40Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 509 of 509 done
- stage 6: 3 of 121 done
- stage 7: 0 of 2 done
- stage checkpoint: 1 of 2 done
- stage kit: 14 of 15 done

## Running
- T980 (lease until 2026-12-13T11:53:11Z)

## Last usage reading
- {"task": "T976", "at": "2026-12-13T07:31:56Z", "output_tokens": 30435, "cache_read_input_tokens": 4496118, "cache_creation_input_tokens": 142789, "input_tokens": 151}
