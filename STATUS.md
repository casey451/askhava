# Ask Hava build status

Updated 2026-12-03T14:55:10Z by runner 0014b2fcb338 (actions).

**Idle since 14:54Z; 772 of 922 done; week 88% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 772 of 922 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 14:54Z (no task in progress)
- **Week:** 88% used, 20.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 14:53Z, 1 min before this update
- **Keeper:** last ran 14:35Z, next wake 17:14Z

## Needs attention
- CLAIMS STOPPED: nightly red on 90ceb774d9e0, failures_since_green 2; no stage passed its exit test
- BLOCKED T874: over budget: Budget stop. Reviewer finding: app/intake/src/conversation.rs coverage below 84.0 floor (generic stop_with and ask_name_address_with held branches; reviewer measured 74.12 vs main 84.72). Fix round moved all checks into non-generic helpers (open_stop, finish_stop, open_name_address) but prehandin coverage still reads conversation.rs 56.73 (about 73.7 without stale llvm-cov records from the reused /mnt/llvm-cov-target). Next: cargo llvm-cov clean --workspace, re-measure with the five-package set, add tests for remaining uncovered branches (cancel_job 608/613, 810, 848-864, 168-169, 100, 759-761; split the task or fix the plan, then run `python3 -m runner --requeue T874 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 15 problem(s) on tasks still to run (+392 on DONE tasks); first: T704: stored context_pct 33% but it measures 38%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T874 | intake: a page variant of the last question (first name and  | BLOCKED | 2 | 4 h 14 min | 14:54Z | Budget stop. Reviewer finding: app/intake/src/conversation.rs coverage below 84.0 floor (generic stop_with and ask_name_ |
| T874 | intake: a page variant of the last question (first name and  | check_failed | 1 | 64 min | 09:12Z |  |
| T966 | Sentinel Rust router panic, log/Sentry and AI transport proo | done | 2 | 75 min | 08:34Z | Reviewer 2 (head b96bd52c36980bcf2de7e2b2425d654c391cc1fc) FINDINGS: app/server/tests/sentinel.rs:198-206 passes sentry_ |
| T897 | runner (harness): rule (b) proves a worker's quiet commit fr | done | 1 | 74 min | 07:45Z |  |
| T896 | payments: the payment timer re-checks its due time, the paus | done | 1 | 67 min | 07:38Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | done | 5 | 49 min | 07:19Z | Reviewer after the findings round (head d71765991e4223d24b055c7f97183e4f756eb347) still found: phone_shaped (app/privacy |
| T966 | Sentinel Rust router panic, log/Sentry and AI transport proo | QUEUED | 1 | 41 min | 07:14Z |  |
| T749 | messaging: the unused `business_pick_waiting` text template  | QUEUED | 2 | 46 min | 06:20Z | runner smoke red on 4a9ce9b82ef5 (bash scripts/smoke.sh, D-3530): / running 13 tests / test td_pick_36_the_code_page_doe |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 4 | 4 min | 05:31Z | PLAN GAP: app/picks/src/handlers.rs:107-110 and app/picks/src/reminder_run.rs:189-191: the original pick email (template |
| T870 | server and portals: her data download includes the conversat | done | 1 | 64 min | 04:30Z |  |
| T964 | Harness: conditional post-intent Confirm fault | done | 1 | 54 min | 03:36Z |  |
| T963 | Site: suspension banner status role | done | 1 | 49 min | 03:30Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 1 | 3 min | 03:15Z | PLAN GAP: app/picks/src/handlers.rs:109 and app/messaging/templates/en.json:352 — the original pick email has no Confirm |
| T955 | E2e harness: shared positive-first journey evidence and fake | done | 3 | 37 min | 02:45Z | Reviewer 2 on head 1c8e9acc29ea773e3f7281fc0a4357ce7a1861eb: FINDINGS. tests/e2e/journey_proof.ts:76-81 phoneForms() cov |
| T957 | Licensing: preserve full state-record subclass names | done | 1 | 61 min | 02:09Z |  |
| T873 | intake: transport-neutral page variants of the timing, night | done | 2 | 69 min | 01:57Z | T873: built and committed (317763ae58 on 90a4fb4e70): migration 0219 warned_by, page variants in service.rs, consent gua |
| T955 | E2e harness: shared positive-first journey evidence and fake | QUEUED | 2 | 35 min | 01:41Z |  |
| T955 | E2e harness: shared positive-first journey evidence and fake | QUEUED | 1 | 1 min | 00:59Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | BLOCKED | 4 | 19 min | 00:57Z |  |
| T850 | e2e: clock-aware seed options in `keyed.ts` and `j2.ts`, old | done | 1 | 49 min | 23:48Z |  |
| T936 | portals: CR-PORTALS P02, a Confirm code is checked against a | done | 1 | 2 h 3 min | 23:43Z |  |
| T880 | harness: the vault-reader scan covers T862's two conversatio | done | 1 | 39 min | 23:38Z |  |
| T873 | intake: transport-neutral page variants of the timing, night | BLOCKED | 1 | 30 min | 22:49Z |  |
| T956 | Stand-ins (harness): fake Verify email and attempt evidence | done | 1 | 56 min | 21:54Z |  |
| T864 | intake: web dispatch after the code through ZIP, the replaye | done | 1 | 91 min | 21:27Z |  |
| T746 | server and portals: the business's Quote page and Confirm pa | done | 1 | 100 min | 20:24Z |  |
| T877 | privacy: the update address can come from the web chat (sour | done | 3 | 62 min | 20:17Z | review_missing on 21ab5add33ef (D-3728): not proven reviewed or worker-made / (b) 21ab5add33ef Move claude/task/T877-upd |
| T935 | intake and portals: CR-PORTALS P01, a photo yes/remove answe | done | 1 | 90 min | 19:00Z |  |
| T877 | privacy: the update address can come from the web chat (sour | QUEUED | 2 | 37 min | 18:48Z |  |
| T877 | privacy: the update address can come from the web chat (sour | check_failed | 1 | 67 min | 16:42Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | check_failed | 3 | 49 min | 16:19Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | QUEUED | 2 | 52 min | 14:59Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 727 · unstarted 9
**Tasks merged (throughput only):** 772 of 922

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
- Pacing (session_reading 2026-12-03T10:00:19Z (week)): week: 174.0M used, 20.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-18T08:28:14Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 415 of 458 done
- stage 6: 0 of 112 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T874", "at": "2026-12-03T14:54:06Z", "input_tokens": 296, "cache_creation_input_tokens": 275128, "cache_read_input_tokens": 10410044, "output_tokens": 67411}
