# Ask Hava build status

Updated 2026-11-28T21:26:26Z by runner 52fa774e84c4 (actions).

**Idle since 21:08Z; 699 of 830 done; week 31% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 699 of 830 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 21:08Z (no task in progress)
- **Week:** 31% used, 134.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 21:26Z, 0 min before this update
- **Keeper:** last ran 21:26Z, next wake 21:46Z

## Needs attention
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T896 (since 2026-11-28T19:49:05Z, no attempt used; a plan change fixes it): T896: prompt kit/prompts/T896.md is missing; run scripts/gen_prompts.py; T896: branch claude/task/T896-plan-health is named by its requirements, tests or reads, but neither it nor a dependency owns it and it does not exist yet
- Strict plan check red: 5 problem(s) on tasks still to run (+356 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T881 | runner (harness): a blocked or stopped attempt's work is kep | MERGE_PENDING | 2 | 64 min | 21:08Z | PLAN GAP: outside ownership: kit/state_schema.json / The wip.kind enum (kit/state_schema.json:429-434) is ["review","pla |
| T865 | intake: the direct outbox callers and the background quote a | QUEUED | 1 | 66 min | 19:34Z | review_missing on 236985da14a8 (D-3728): not proven reviewed or worker-made / (b) 7bfbf36579fa Resync: keep D-6029 appen |
| T865 | intake: the direct outbox callers and the background quote a | resync | 1 | 86 min | 17:04Z |  |
| T857 | intake: `queue_text` and `queue_body` behind the guard; a pa | done | 2 | 87 min | 15:03Z | Reviewer after the findings round still ended FINDINGS (head 087e75d9e56d022ae4ccc32727da20b554b306d1): app/intake/CLAUD |
| T881 | runner (harness): a blocked or stopped attempt's work is kep | BLOCKED | 1 | 7 min | 13:07Z |  |
| T857 | intake: `queue_text` and `queue_body` behind the guard; a pa | QUEUED | 1 | 2 h 29 min | 12:51Z |  |
| T872 | intake: the age stop closes and purges even when its text is | done | 1 | 73 min | 08:47Z |  |
| T879 | harness: a flake-run workflow that runs named tests many tim | done | 2 | 57 min | 06:56Z | Reviewer after the findings round still ends REVIEW-VERDICT: FINDINGS (head 97d7be0793d47a6bd0fca5b8b6517f58cab29aaf). F |
| T879 | harness: a flake-run workflow that runs named tests many tim | QUEUED | 1 | 62 min | 05:51Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 5 | 64 min | 04:41Z | PLAN GAP: tests/e2e/j1_homeowner.spec.ts:302 (not owned by T849; the per-IP limit is in app/portals/src/pick_flow.rs:846 |
| T811 | server: the Confirm link's code goes by email to a person wi | done | 1 | 2 h 19 min | 02:05Z |  |
| T871 | portals: the link-only code send and check that email a pers | done | 1 | 114 min | 23:00Z |  |

### Plan and harness merges on main
- 20:45Z Plan: Sonnet as the default build worker where the brief allows; helper-reuse rule; T897 quiet-commit proof (D-6041) (#1546)
- 19:41Z Plan: money code review follow-ups (T746, T132, T381, new T896) (D-6040) (#1544)
- 19:09Z Plan: consent review follow-ups T893-T895 (D-6038) and PF-NEWTASKS fixes (D-6039) (#1543)
- 18:57Z Plan: PF-NEXT8B pre-flight fixes; T878 split into T892 (storage) and T878 (choice) (D-6037) (#1542)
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

## Progress (requirements verified)

**Requirements verified:** 483 of 736 (65.6%) · partial 244 · unstarted 9
**Tasks merged (throughput only):** 699 of 830

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 30 | 5 | 0 | 35 |
| ai | 11 | 15 | 3 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 20 | 15 | 0 | 35 |
| fees | 24 | 28 | 0 | 52 |
| intake | 11 | 32 | 1 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 41 | 7 | 0 | 48 |
| lifecycle | 23 | 5 | 0 | 28 |
| messaging | 24 | 21 | 0 | 45 |
| ops-recovery | 37 | 16 | 1 | 54 |
| privacy | 14 | 17 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 38 | 18 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 28 | 24 | 3 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 31 | 1 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-11-28T19:35:10Z (week)): week: 60.0M used, 134.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-10T18:48:39Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 342 of 402 done
- stage 6: 0 of 75 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T881", "at": "2026-11-28T21:08:57Z", "cache_creation_input_tokens": 162112, "output_tokens": 54325, "cache_read_input_tokens": 5998610, "input_tokens": 159}
