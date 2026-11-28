# Ask Hava build status

Updated 2026-11-28T17:06:18Z by runner 34f4a19c2ede (manual).

**Idle since 17:04Z; 699 of 824 done; week 28% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 699 of 824 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 17:04Z (no task in progress)
- **Week:** 28% used, 142.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 17:06Z, 0 min before this update
- **Keeper:** last ran 15:13Z, next wake 15:33Z

## Needs attention
- CLAIMS STOPPED: nightly success on f40a8e4da247, failures_since_green 0; no stage passed its exit test
- BLOCKED T881: plan gap reported: PLAN GAP: outside ownership: kit/state_schema.json
The wip.kind enum (kit/state_schema.json:429-434) is ["review","plan_gap"]. T881's acceptance line (kit/prompts/T881.md:11) needs scripts/check_state.py to pass on wip records of kinds stopped and blocked, so the schema must gain both kinds. T881 owns only runner/cycle.py, runner/wip.py and tests/test_runner_wip.py (T881.md:37-39, :45).
Second conflict: goal change (3) (wip_used no longer stops a later attempt's head being kept) breaks tests/test_runner_wip.py:180 (`"wip" not in entry`), which is not in the prompt's superseded-assertion list (; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T881 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T881 (since 2026-11-28T13:07:02Z, no attempt used; a plan change fixes it): outside ownership: kit/state_schema.json
- Strict plan check red: 5 problem(s) on tasks still to run (+356 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T865 | intake: the direct outbox callers and the background quote a | MERGE_PENDING | 1 | 86 min | 17:04Z |  |
| T857 | intake: `queue_text` and `queue_body` behind the guard; a pa | done | 2 | 87 min | 15:03Z | Reviewer after the findings round still ended FINDINGS (head 087e75d9e56d022ae4ccc32727da20b554b306d1): app/intake/CLAUD |
| T881 | runner (harness): a blocked or stopped attempt's work is kep | BLOCKED | 1 | 7 min | 13:07Z | PLAN GAP: outside ownership: kit/state_schema.json / The wip.kind enum (kit/state_schema.json:429-434) is ["review","pla |
| T857 | intake: `queue_text` and `queue_body` behind the guard; a pa | QUEUED | 1 | 2 h 29 min | 12:51Z |  |
| T872 | intake: the age stop closes and purges even when its text is | done | 1 | 73 min | 08:47Z |  |
| T879 | harness: a flake-run workflow that runs named tests many tim | done | 2 | 57 min | 06:56Z | Reviewer after the findings round still ends REVIEW-VERDICT: FINDINGS (head 97d7be0793d47a6bd0fca5b8b6517f58cab29aaf). F |
| T879 | harness: a flake-run workflow that runs named tests many tim | QUEUED | 1 | 62 min | 05:51Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 5 | 64 min | 04:41Z | PLAN GAP: tests/e2e/j1_homeowner.spec.ts:302 (not owned by T849; the per-IP limit is in app/portals/src/pick_flow.rs:846 |
| T811 | server: the Confirm link's code goes by email to a person wi | done | 1 | 2 h 19 min | 02:05Z |  |
| T871 | portals: the link-only code send and check that email a pers | done | 1 | 114 min | 23:00Z |  |
| T856 | intake: a request may be texted only with an `sms` consent r | done | 2 | 2 h 16 min | 19:33Z | PLAN GAP: outside ownership: app/intake/src/replies.rs:367 (and replies.rs:204). The chat raw path web_chat::raw_turn -> |

### Plan and harness merges on main
- 16:43Z Plan: pre-flight fixes for the harness run (D-6035) and the next eight tasks (D-6036) (#1540)
- 16:34Z Plan: split T849 into T890 (e2e files), T849 (Rust, narrowed) and T891 (served +100-day proof) (D-6034) (#1539)
- 16:22Z Plan: split docs/architecture.md into an index and part files, re-point QUEUED reads; T885 (D-6022) (#1535)
- 14:30Z Plan: per-attempt budget (T889, T887) and runner-side E2e/Ally before review (T888) (D-6028) (#1537)
- 13:29Z Plan: efficiency 2: pre-claim split check, cross-cutting pre-flights, flake-run first, T884 runner-side smoke, T886 doc-only review fixes, T857 narrowed,
- 12:32Z Plan: efficiency changes: early full e2e for cross-cutting tasks, split after a second plan gap, keep blocked work (T881, T882), checklist and goal cap (
- 05:06Z Plan: T849 clears J1's own per-IP code buckets before step 6 (D-5998) (#1529)
- 03:05Z Plan: pre-claim routine (drafts, chance-failure runs, coverage floors); T879, T880; T872/T862 drafts (D-5996) (#1526)
- 00:49Z Plan: web-chat update choice: email, text or both (D-5995) (#1524)
- 23:50Z Plan: PF-CHAIN2 fixes for the web-chat consent chain; seams T873-T876 (D-5989) (#1523)
- 22:40Z Harness: workers post a short progress note about every 10 minutes (D-5988) (#1521)
- 20:24Z Plan: T857/T865 drafts bound to T856's guard; under-18 refused text; T872 (D-5982) (#1520)
- 17:23Z Harness: Sonnet-worker trial on T871, T857, T865 from Opus drafts (D-5981) (#1518)

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 727 · unstarted 9
**Tasks merged (throughput only):** 699 of 824

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 0 | 35 |
| ai | 0 | 26 | 3 | 29 |
| businesses | 0 | 57 | 1 | 58 |
| calls | 0 | 25 | 0 | 25 |
| consent | 0 | 35 | 0 | 35 |
| fees | 0 | 52 | 0 | 52 |
| intake | 0 | 43 | 1 | 44 |
| job-cards | 0 | 24 | 0 | 24 |
| licensing | 0 | 48 | 0 | 48 |
| lifecycle | 0 | 28 | 0 | 28 |
| messaging | 0 | 45 | 0 | 45 |
| ops-recovery | 0 | 53 | 1 | 54 |
| privacy | 0 | 31 | 0 | 31 |
| quiet-hours | 0 | 9 | 0 | 9 |
| quotes-pick | 0 | 56 | 0 | 56 |
| recurring | 0 | 11 | 0 | 11 |
| security | 0 | 52 | 3 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-11-28T15:13:18Z (week)): week: 52.0M used, 142.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-12T14:33:38Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 342 of 393 done
- stage 6: 0 of 75 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T865", "at": "2026-11-28T17:04:03Z", "output_tokens": 57171, "cache_creation_input_tokens": 222149, "cache_read_input_tokens": 7357204, "input_tokens": 177}
