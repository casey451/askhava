# Ask Hava build status

Updated 2026-12-20T02:36:16Z by runner 771ce5946537 (actions).

**Idle since 02:18Z; 897 of 1003 done; week 66% used, resets Thu 2026-12-24 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 897 of 1003 build tasks (owner gates not counted)
- **Stage:** stage 6; stage proofs recorded: 1, 2, 3, 4, 5
- **Lane:** idle since 02:18Z (no task in progress)
- **Week:** 66% used, 66.0M tokens left; resets Thu 2026-12-24 17:00Z (10:00 am Phoenix)
- **Last run:** 02:36Z, 0 min before this update
- **Keeper:** last ran 02:30Z, next wake 02:50Z

## Needs attention
- BLOCKED T299: runner smoke red on 771e3b70c0bf (bash scripts/smoke.sh, D-3530):
test td_sec_14_other_kinds_state_forbidden ... ok
test td_sec_14_other_kinds_foreign_unknown_and_expired ... ok
test td_sec_14_own_pick_state_forbids_the_step ... ok
test td_sec_14_photo_link_expired_and_another_persons ... ok
test td_sec_14_payment_method_cells ... ok
test td_sec_14_pick_urls_other_unknown_malformed ... ok
test td_sec_14_quote_link_unknown_and_log_redaction ... ok
test td_sec_14_press_is_a_nonce_not_a_capability ... ok
test td_sec_14_quote_pick_fields_and_state_forbidden ... ok
test td_sec_14_quote_pick_forged_package ... ok
test td_sec_14_signin_used_and_unknown_token ... ok
test td_sec_14_update_links_foreign_unknown_used_and_expired ... ok

failures:

---- sec_033_planted_sentinels_appear_only_on_their_one_page stdout ----

thread 'sec_033_planted_sentinels_appear_only_on_their_one_page' (513683) panicked at tests/integration/tests/browser_tamper.rs:2982:9:
assertion `left == right` failed: sentinel leaked
  left: ["log@418945"]
 right: []
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    sec_033_planted_sentinels_appear_only_on_their_one_page

test result: FAILED. 69 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 21.53s

error: test failed, to rerun pass `-p askhava-integration --test browser_tamper`
- BLOCKED T511: stage proof missing (the proof waits for: stage 6's proof is recorded by hand (`python3 -m runner --record-proof 6 --evidence TEXT`) (its real sandboxes, test site, ZAP scan, restore drill, T242 review and war games run outside nightly-main, and T140's audit and T171's drill are reports))
- BLOCKED T1020: plan gap reported: PLAN GAP: outside ownership: runner/hermes_intake.py
T1020 needs git write methods push_task_branch and delete_ready on HermesGit (runner/hermes_intake.py ~95-121) and CliGit (~531-589); the file is owned by T1019/T1021, not T1020. D-7430 (docs/decisions.md:3868) says they come with T1020. grep shows neither method exists in runner/, tests/ or scripts/. Existing Env methods (push_branch, delete_train_ref, delete_wip_ref) cannot build the patch commit or delete with --force-with-lease. Smallest fix: add runner/hermes_intake.py (and possibly tests/test_runner_hermes_intake.py) to T1020's owned p; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T1020 --plan-fix D-### --reason "..."` (D-2859)
- Waiting for Casey: T127
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T1020 (since 2026-12-20T02:18:58Z, no attempt used; a plan change fixes it): outside ownership: runner/hermes_intake.py
- OWNED GAP T552 (DONE, since 2026-12-13T18:46:27Z; a later task or plan change must add it): T552: docs/archive/for-casey-review-phase1.md missing on main; T552: docs/reviews/doc-maps/T552.json missing on main
- Strict plan check red: 7 problem(s) on tasks still to run (+124 on DONE tasks); first: T511: stored context_pct 63% but it measures 68%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T1020 | runner (harness): claim, branch and finish Hermes HX tasks i | BLOCKED | 1 | 3 min | 02:18Z | PLAN GAP: outside ownership: runner/hermes_intake.py / T1020 needs git write methods push_task_branch and delete_ready o |
| T1022 | runner and tests (harness): a red smoke keeps every panic an | MERGE_PENDING | 1 | 102 min | 02:09Z |  |
| T1021 | runner (harness): Hermes intake rule 6 counts only the test  | done | 3 | 64 min | 00:01Z | PLAN GAP: outside ownership: docs/reviews/hermes-intake-design.md / Whitespace inside an attribute slips past rule 6e(i) |
| T299 | server and intake: the AI client built once per process and  | BLOCKED | 8 | 3 h 10 min | 22:42Z | PLAN GAP: kit/tasks.json:64629 (T915 cites) says app/server/src/inbound_text.rs:882, which is a blank line on the T299 b |
| T1021 | runner (harness): Hermes intake rule 6 counts only the test  | BLOCKED | 2 | 9 min | 04:26Z |  |
| T1021 | runner (harness): Hermes intake rule 6 counts only the test  | QUEUED | 1 | 17 min | 02:44Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 493 of 736 (67.0%) · partial 238 · unstarted 5
**Tasks merged (throughput only):** 897 of 1003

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
- Pacing (session_reading 2026-12-20T02:14:01Z (week)): week: 128.0M used, 66.0M left, resets 2026-12-24T17:00:00Z; projected finish 2027-01-03T13:26:04Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 510 of 510 done
- stage 6: 18 of 127 done
- stage 7: 0 of 2 done
- stage checkpoint: 12 of 15 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T1020", "at": "2026-12-20T02:18:58Z", "input_tokens": 39, "cache_creation_input_tokens": 74787, "cache_read_input_tokens": 649252, "output_tokens": 8795}
