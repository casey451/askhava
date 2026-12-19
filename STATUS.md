# Ask Hava build status

Updated 2026-12-19T04:36:58Z by runner 179c60d8355b (actions).

**Idle since 04:26Z; 896 of 1002 done; week 52% used, resets Thu 2026-12-24 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 896 of 1002 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 04:26Z (no task in progress)
- **Week:** 52% used, 98.0M tokens left; resets Thu 2026-12-24 17:00Z (10:00 am Phoenix)
- **Last run:** 04:36Z, 0 min before this update
- **Keeper:** last ran 04:36Z, next wake 10:16Z

## Needs attention
- BLOCKED T299: plan gap reported: PLAN GAP: kit/tasks.json:64629 (T915 cites) says app/server/src/inbound_text.rs:882, which is a blank line on the T299 branch (the cited doc comment moves to 883 because T299's reviewed changes add one line above it; T915's goal text at kit/tasks.json:64573 names :882 too). scripts/validate_tasks.py fails prehandin with only that error. kit/tasks.json is not owned by T299. ai_wiring passed 17/17. Fix: change T915's cite (and goal mention) from :882 to :883.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T299 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T1021: plan gap reported: PLAN GAP: outside ownership: docs/reviews/hermes-intake-design.md
Whitespace inside an attribute slips past rule 6e(i) (`# [ignore]`, `#[ ignore]`, `#[cfg (any())]`, `cfg! (test)`). Section 7 line 80 matches exact strings with no whitespace allowance, so code alone cannot fix it without contradicting the doc. Fix needs a section 7 amendment (match 6d/6e against the line with whitespace removed) plus a decisions entry; the design doc is read-only for T1021 (kit/prompts/T1021.md:40-42). Reviewer confirmed (kit/prompts/T1021.md:35-45,86; docs/reviews/hermes-intake-design.md:77,80).; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1021 --plan-fix D-### --reason "..."` (D-2859)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1021 (since 2026-12-19T04:26:04Z, no attempt used; a plan change fixes it): outside ownership: docs/reviews/hermes-intake-design.md
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 8 problem(s) on tasks still to run (+124 on DONE tasks); first: T511: stored context_pct 63% but it measures 68%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1021 | runner (harness): Hermes intake rule 6 counts only the test  | BLOCKED | 2 | 9 min | 04:26Z | PLAN GAP: outside ownership: docs/reviews/hermes-intake-design.md / Whitespace inside an attribute slips past rule 6e(i) |
| T1021 | runner (harness): Hermes intake rule 6 counts only the test  | QUEUED | 1 | 17 min | 02:44Z |  |
| T1019 | runner (harness): Hermes intake checks, signer file, switch  | done | 1 | 70 min | 22:41Z |  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 7 | 10 min | 21:18Z | PLAN GAP: kit/tasks.json:64629 (T915 cites) says app/server/src/inbound_text.rs:882, which is a blank line on the T299 b |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 6 | 2 min | 18:24Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 493 of 736 (67.0%) · partial 238 · unstarted 5
**Tasks merged (throughput only):** 896 of 1002

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 32 | 3 | 0 | 35 |
| ai | 15 | 13 | 1 | 29 |
| businesses | 41 | 16 | 1 | 58 |
| calls | 19 | 6 | 0 | 25 |
| consent | 28 | 7 | 0 | 35 |
| fees | 23 | 29 | 0 | 52 |
| intake | 23 | 21 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 32 | 13 | 0 | 45 |
| ops-recovery | 32 | 21 | 1 | 54 |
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
- Pacing (session_reading 2026-12-19T02:55:18Z (week)): week: 96.0M used, 98.0M left, resets 2026-12-24T17:00:00Z; projected finish 2027-01-02T13:27:42Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 18 of 127 done
- stage 7: 0 of 2 done
- stage checkpoint: 11 of 14 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T1021", "at": "2026-12-19T04:26:04Z", "cache_read_input_tokens": 268220, "output_tokens": 6443, "cache_creation_input_tokens": 53561, "input_tokens": 24}
