# Ask Hava build status

Updated 2026-11-29T18:23:54Z by runner 8d34454767f3 (manual).

**Idle since 18:20Z; 707 of 842 done; week 41% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 707 of 842 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 18:20Z (no task in progress)
- **Week:** 41% used, 112.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 18:22Z, 1 min before this update
- **Keeper:** last ran 18:21Z, next wake 18:41Z

## Needs attention
- CLAIMS STOPPED: nightly success on 34f4a19c2ede, failures_since_green 0; no stage passed its exit test
- BLOCKED T886: Reviewer after the findings round still ended REVIEW-VERDICT: FINDINGS (head 0d405d2be074c2967f55d9b14c5ec9f1e86dc7ff).
1. runner/review_proof.py:285 and :32: JS line terminators (lone CR, U+2028, U+2029) hide code after a // line in .ts; git output read with universal newlines drops the extra row; `// one alert(1);` accepted by check. Fix: refuse any changed line or diff holding \r, U+2028, U+2029 or other control/Unicode line breaks; read git output without universal newlines.
2. runner/review_proof.py:350-354: nested template literal in .ts (`a ${x ? `\n// fake\n` : ''} b`) flips the lexer, so a // line inside the template counts as a comment; same for a regex literal holding a quote. Fix: refuse .ts changes when the file has `${` inside a template or a regex literal with a quote, or treat any line after an unbalanced backtick as code.
3. runner/review_proof.py:356-357: Rust C raw strings cr"..." / cr#"..."# not recognised by RAW_STRING (prefix c). Fix: allow optional c/b prefix before r.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 5 problem(s) on tasks still to run (+352 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T886 | runner (harness): a reviewer may commit a doc-only fix after | BLOCKED | 3 | 31 min | 18:20Z | Reviewer after the findings round still ended REVIEW-VERDICT: FINDINGS (head 5f5be9b6d662125f41c513474efac4f10426cee1).  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | QUEUED | 2 | 24 min | 17:37Z |  |
| T909 | runner cache (harness): the dev profile drops debug info so  | done | 1 | 56 min | 16:10Z |  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | QUEUED | 1 | 20 min | 15:05Z |  |
| T907 | Tests (harness): TD-OPS-20's help-email leak scan ignores th | done | 1 | 2 h 4 min | 13:59Z |  |
| T884 | runner (harness): the runner smokes every hand-in head itsel | done | 2 | 48 min | 10:28Z | Ci: failure; Coverage: failure / Coverage failed at step: Branch coverage (cargo llvm-cov on the pinned nightly) / test  |
| T884 | runner (harness): the runner smokes every hand-in head itsel | check_failed | 1 | 2 h 18 min | 08:42Z |  |
| T865 | intake: the direct outbox callers and the background quote a | done | 2 | 54 min | 05:51Z | review_missing on 236985da14a8 (D-3728): not proven reviewed or worker-made / (b) 7bfbf36579fa Resync: keep D-6029 appen |
| T883 | harness: a workflow and script checklist for workers and rev | done | 1 | 84 min | 03:38Z |  |
| T885 | harness: the architecture part files can become a shared pat | done | 1 | 78 min | 01:30Z |  |
| T882 | runner (harness): the next attempt continues a kept WIP head | done | 1 | 77 min | 23:39Z |  |
| T881 | runner (harness): a blocked or stopped attempt's work is kep | done | 2 | 64 min | 21:08Z | PLAN GAP: outside ownership: kit/state_schema.json / The wip.kind enum (kit/state_schema.json:429-434) is ["review","pla |
| T865 | intake: the direct outbox callers and the background quote a | QUEUED | 1 | 66 min | 19:34Z |  |

### Plan and harness merges on main
- 17:54Z Plan: PF-NEXT8B and CR-T884 fixes, new T910 smoke exit verdict (D-6089) (#1570)
- 17:24Z Plan: age-stop pre-flight fixes for T905, T898, T899, T906 (D-6087) (#1568)
- 17:09Z Plan: T908 narrowed chance rerun + T824 page-session check (D-6086) (#1567)
- 15:04Z Plan: T909 dev profile without debug info, so the smoke cache fits (D-6075) (#1564)
- 13:12Z Plan: T908 chance-failure rerun (D-6074) (#1563)
- 09:57Z Plan: T907 help-email leak-scan chance flake fix (D-6068) (#1561)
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

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 727 · unstarted 9
**Tasks merged (throughput only):** 707 of 842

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
- Pacing (session_reading 2026-11-29T17:39:00Z (week)): week: 82.0M used, 112.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-11T16:02:15Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 350 of 413 done
- stage 6: 0 of 76 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T886", "at": "2026-11-29T18:20:21Z", "cache_creation_input_tokens": 228526, "input_tokens": 169, "output_tokens": 89922, "cache_read_input_tokens": 4803816}
