# Ask Hava build status

Updated 2026-12-16T10:25:50Z by runner a19f31872869 (actions).

**Building: T1013 in progress since 10:25Z; 893 of 999 done; week 92% used, resets Thu 2026-12-17 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 893 of 999 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** lane 1: T1013 claimed 10:25Z, lease until 13:25Z
- **Week:** 92% used, 10.0M tokens left; resets Thu 2026-12-17 17:00Z (10:00 am Phoenix)
- **Last run:** 10:15Z, 10 min before this update
- **Keeper:** last ran 10:14Z, next wake 10:34Z

## Needs attention
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T1018: plan gap reported: PLAN GAP: outside ownership: tests/test_failure_drills.py. test_gate_answer_is_not_lost_when_a_worker_is_running (lines 543-551) has gate T127 depend on running T001 and expects "accounts done" to clear it to DONE; D-7359 forbids that. The test needs line 551 changed to expect WAITING_FOR_OWNER with the answer acked and held (held_answer == "accounts done"). Confirmed by a second reviewer: no change in owned paths satisfies both. Smallest fix: add tests/test_failure_drills.py to T1018's owned files, or a follow-up harness task, with a decisions.md entry citing D-7359.; the last pre-hand-in gat; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1018 --plan-fix D-### --reason "..."` (D-2859)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1018 (since 2026-12-16T10:12:07Z, no attempt used; a plan change fixes it): outside ownership: tests/test_failure_drills.py. test_gate_answer_is_not_lost_when_a_worker_is_running (lines 543-551) has gate T127 depend on running T001 and expects "accounts done" to clear it to DONE; D-7359 forbids that. The test needs line 551 changed to expect WAITING_FOR_OWNER with the answer acked and held (held_answer == "accounts done"). Confirmed by a second reviewer: no change in owned paths satisfies both. Smallest fix: add tests/test_failure_drills.py to T1018's owned files, or a follow-up harness task, with a decisions.md entry citing D-7359.; the last pre-hand-in gate before it: runner smoke red on 0bb4f06bcce0 (bash scripts/smoke.sh, D-3530):
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 7 problem(s) on tasks still to run (+101 on DONE tasks); first: T511: stored context_pct 63% but it measures 70%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1013 | Start-path documents trimmed: constitution, sources, brief,  | QUEUED | 2 | 33 min | 10:13Z | Reviewer 2 on head e815793ed10bd0f82cbe4fc05beef25b774dc189: FINDINGS. Both reviewer-1 findings fixed (brief lines 214/2 |
| T1018 | runner (harness): an owner answer cannot clear a gate whose  | BLOCKED | 1 | 18 min | 10:12Z | PLAN GAP: outside ownership: tests/test_failure_drills.py. test_gate_answer_is_not_lost_when_a_worker_is_running (lines  |
| T1013 | Start-path documents trimmed: constitution, sources, brief,  | QUEUED | 1 | 38 min | 09:26Z |  |
| T1014 | Governed registers brought current: integration closure, ris | done | 2 | 47 min | 08:47Z | Reviewer of head 91987572ff762866524a2792e87f3ac70131d821 ended FINDINGS. Finding 1 (blocking): in docs/reviews/doc-maps |
| T1009 | validate_tasks (harness): one listed rename sweep task may p | done | 1 | 61 min | 08:32Z |  |
| T1014 | Governed registers brought current: integration closure, ris | QUEUED | 1 | 17 min | 07:49Z |  |
| T1012 | check_doc_compaction (harness): citations in history files n | done | 1 | 31 min | 07:06Z |  |
| T1008 | old-name rename tool (harness): a deterministic tool that sw | done | 1 | 80 min | 04:50Z |  |
| T1005 | runner (harness): the pre-session smoke cap rises from 35 to | done | 1 | 39 min | 01:25Z |  |
| T1007 | validate_tasks (harness): T1006 joins the before-accounts li | done | 1 | 42 min | 22:38Z |  |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 5 | 49 min | 20:43Z | Reviewer (head 2062749942cc5dc7b32e1dcbf391bf84e4d2e13e) FINDINGS: / 1. app/intake/src/order_dispatch.rs:219-244 ai_answ |
| T1001 | validate_tasks (harness): T1000 joins the before-accounts li | done | 1 | 43 min | 13:13Z |  |
| T632 | privacy and messaging: a send-time reader of her conversatio | done | 1 | 64 min | 11:19Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 731 · unstarted 5
**Tasks merged (throughput only):** 893 of 999

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 0 | 35 |
| ai | 0 | 28 | 1 | 29 |
| businesses | 0 | 57 | 1 | 58 |
| calls | 0 | 25 | 0 | 25 |
| consent | 0 | 35 | 0 | 35 |
| fees | 0 | 52 | 0 | 52 |
| intake | 0 | 44 | 0 | 44 |
| job-cards | 0 | 24 | 0 | 24 |
| licensing | 0 | 48 | 0 | 48 |
| lifecycle | 0 | 28 | 0 | 28 |
| messaging | 0 | 45 | 0 | 45 |
| ops-recovery | 0 | 53 | 1 | 54 |
| privacy | 0 | 31 | 0 | 31 |
| quiet-hours | 0 | 9 | 0 | 9 |
| quotes-pick | 0 | 56 | 0 | 56 |
| recurring | 0 | 11 | 0 | 11 |
| security | 0 | 53 | 2 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-16T10:14:26Z (week)): week: 184.0M used, 10.0M left, resets 2026-12-17T17:00:00Z; projected finish 2026-12-30T18:36:14Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 18 of 127 done
- stage 7: 0 of 2 done
- stage checkpoint: 8 of 11 done
- stage kit: 14 of 15 done

## Running
- T1013 (lease until 2026-12-16T13:25:27Z)

## Last usage reading
- {"task": "T1013", "at": "2026-12-16T10:13:50Z", "cache_read_input_tokens": 8862012, "input_tokens": 261, "output_tokens": 83360, "cache_creation_input_tokens": 286610}
