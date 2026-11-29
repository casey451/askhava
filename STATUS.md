# Ask Hava build status

Updated 2026-11-29T21:59:45Z by runner 939e1401663c (manual).

**Building: T910 in progress since 21:51Z; 707 of 844 done; week 43% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 707 of 844 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T910 claimed 21:51Z, lease until 00:59Z
- **Week:** 43% used, 108.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 21:59Z, 0 min before this update
- **Keeper:** last ran 21:43Z, next wake 22:03Z

## Needs attention
- CLAIMS STOPPED: nightly red on e006644297ad, failures_since_green 1; no stage passed its exit test
- BLOCKED T886: Ci: failure; Python: failure; Checks: failure
Checks failed at step: Rust dependency audit (cargo-audit, cargo-deny)
Warning:   unmaintained
Title:     `basic-toml` is unmaintained
Date:      2026-09-26
ID:        RUSTSEC-2026-0374
URL:       https://rustsec.org/advisories/RUSTSEC-2026-0374
Crate:     proc-macro-error2
Version:   2.0.1
Warning:   unmaintained
Title:     proc-macro-error2 is unmaintained
Date:      2026-06-07
ID:        RUSTSEC-2026-0173
URL:       https://rustsec.org/advisories/RUSTSEC-2026-0173
error: 1 vulnerability found!
warning: 2 allowed warnings found
##[error]Process completed with exit code 1.
Python failed at step: Unit, contract and drill tests (pytest)
E        +    where <function doc_only at 0x7fdd51ef1a80> = rp.doc_only
tests/test_runner_doc_fix.py:184: AssertionError
=========================== short test summary info ============================
FAILED tests/test_runner_doc_fix.py::test_an_unreadable_list_or_include_scan_is_refused[main:kit/tasks.json] - AssertionError: assert '' != ''
 +  where '' = <function doc_only at 0x7fdd51ef1a80>('75a9750b6e0b065be726f1d89751bec7f668f37c', {'id': 'K10', 'deps': [], 'type': 'kit', 'owns': ['docs/k10/'], ...}, <function test_an_unreadable_list
 +    where <function doc_only at 0x7fdd51ef1a80> = rp.doc_only
1 failed, 6054 passed, 20 skipped in 195.92s (0:03:15)
##[error]Process completed with exit code 1.
Ci failed at step: All five jobs passed
##[error]Process completed with exit code 1.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 5 problem(s) on tasks still to run (+352 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T886 | runner (harness): a reviewer may commit a doc-only fix after | check_failed | 4 | 41 min | 21:02Z | Reviewer after the findings round still ended REVIEW-VERDICT: FINDINGS (head 5f5be9b6d662125f41c513474efac4f10426cee1).  |
| T886 | runner (harness): a reviewer may commit a doc-only fix after | BLOCKED | 3 | 31 min | 18:20Z |  |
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

### Plan and harness merges on main
- 20:33Z Plan: pre-claim drafts for T910, T889, T887 (D-6093) (#1575)
- 19:48Z Plan: T886 last-attempt hardening (D-6092) (#1574)
- 18:47Z Plan: T886 .md-only doc fixes and PF-NEXT8C fixes (D-6091) (#1572)
- 18:32Z Plan: age-stop second pre-flight — scrubber sentence boundary, T898 split (D-6090) (#1571)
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

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 727 · unstarted 9
**Tasks merged (throughput only):** 707 of 844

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
- Pacing (session_reading 2026-11-29T21:43:00Z (week)): week: 86.0M used, 108.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-11T22:31:51Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 350 of 416 done
- stage 6: 0 of 76 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T910 (lease until 2026-11-30T00:59:12Z)

## Last usage reading
- {"task": "T886", "at": "2026-11-29T21:02:53Z", "cache_creation_input_tokens": 241068, "cache_read_input_tokens": 4450446, "input_tokens": 158, "output_tokens": 76243}
