# Ask Hava build status

Updated 2026-11-29T04:57:41Z by runner 75e47891c75c (actions).

**Building: T865 in progress since 04:56Z; 703 of 838 done; week 34% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 703 of 838 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T865 claimed 04:56Z, lease until 07:56Z
- **Week:** 34% used, 126.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 04:23Z, 33 min before this update
- **Keeper:** last ran 04:19Z, next wake 04:39Z

## Needs attention
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T905 (since 2026-11-29T04:56:57Z, no attempt used; a plan change fixes it): T905: prompt kit/prompts/T905.md is missing; run scripts/gen_prompts.py; T905: branch claude/task/T905-plan-health is named by its requirements, tests or reads, but neither it nor a dependency owns it and it does not exist yet
- Strict plan check red: 5 problem(s) on tasks still to run (+352 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T883 | harness: a workflow and script checklist for workers and rev | done | 1 | 84 min | 03:38Z |  |
| T885 | harness: the architecture part files can become a shared pat | done | 1 | 78 min | 01:30Z |  |
| T882 | runner (harness): the next attempt continues a kept WIP head | done | 1 | 77 min | 23:39Z |  |
| T881 | runner (harness): a blocked or stopped attempt's work is kep | done | 2 | 64 min | 21:08Z | PLAN GAP: outside ownership: kit/state_schema.json / The wip.kind enum (kit/state_schema.json:429-434) is ["review","pla |
| T865 | intake: the direct outbox callers and the background quote a | QUEUED | 1 | 66 min | 19:34Z | review_missing on 236985da14a8 (D-3728): not proven reviewed or worker-made / (b) 7bfbf36579fa Resync: keep D-6029 appen |
| T865 | intake: the direct outbox callers and the background quote a | resync | 1 | 86 min | 17:04Z |  |
| T857 | intake: `queue_text` and `queue_body` behind the guard; a pa | done | 2 | 87 min | 15:03Z | Reviewer after the findings round still ended FINDINGS (head 087e75d9e56d022ae4ccc32727da20b554b306d1): app/intake/CLAUD |
| T881 | runner (harness): a blocked or stopped attempt's work is kep | BLOCKED | 1 | 7 min | 13:07Z |  |
| T857 | intake: `queue_text` and `queue_body` behind the guard; a pa | QUEUED | 1 | 2 h 29 min | 12:51Z |  |
| T872 | intake: the age stop closes and purges even when its text is | done | 1 | 73 min | 08:47Z |  |
| T879 | harness: a flake-run workflow that runs named tests many tim | done | 2 | 57 min | 06:56Z | Reviewer after the findings round still ends REVIEW-VERDICT: FINDINGS (head 97d7be0793d47a6bd0fca5b8b6517f58cab29aaf). F |
| T879 | harness: a flake-run workflow that runs named tests many tim | QUEUED | 1 | 62 min | 05:51Z |  |

### Plan and harness merges on main
- 04:51Z Plan: age-stop pre-flight fixes — scrubber exemption T905, T898 grammar, T899 split to T906 (D-6062) (#1557)
- 03:10Z Plan: T902 API-error wait; split T903 into delta re-review and T904 effort wiring (D-6061) (#1555)
- 02:40Z Plan: effort wiring and delta re-review harness task T903 (D-6060) (#1554)
- 01:06Z Plan: claim_first gains T883 and T865 after T882 (D-6054) (#1551)
- 00:48Z Plan: merge-wait skip (T902), T871 review follow-ups, efficiency log (D-6053) (#1550)
- 00:25Z Plan: child-safety age stop fixes T898-T901, T818 retired (D-6047) (#1548)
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

## Progress (requirements verified)

**Requirements verified:** 482 of 736 (65.5%) · partial 245 · unstarted 9
**Tasks merged (throughput only):** 703 of 836

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 30 | 5 | 0 | 35 |
| ai | 11 | 15 | 3 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 20 | 15 | 0 | 35 |
| fees | 24 | 28 | 0 | 52 |
| intake | 11 | 32 | 1 | 44 |
| job-cards | 16 | 8 | 0 | 24 |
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
- Pacing (session_reading 2026-11-29T04:18:41Z (week)): week: 68.0M used, 126.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-10T22:25:51Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 346 of 410 done
- stage 6: 0 of 76 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T865 (lease until 2026-11-29T07:56:57Z)

## Last usage reading
- {"task": "T883", "at": "2026-11-29T03:38:37Z", "cache_read_input_tokens": 3272772, "input_tokens": 163, "cache_creation_input_tokens": 191020, "output_tokens": 44000}
