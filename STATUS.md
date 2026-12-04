# Ask Hava build status

Updated 2026-12-04T16:30:03Z by runner cda7035a2efa (actions).

**Building: T749 in progress since 15:50Z; 782 of 929 done; week 7% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 782 of 929 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T749 claimed 15:50Z, lease until 19:06Z; lane 3: T894 claimed 16:07Z, lease until 19:26Z
- **Week:** 7% used, 178.3M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 16:29Z, 0 min before this update
- **Keeper:** last ran 15:37Z, next wake 15:57Z

## Needs attention
- BLOCKED T718: plan gap reported: PLAN GAP: outside ownership: app/intake/src/picture_text.rs, app/intake/src/web_dispatch.rs. picture_text.rs:200 binds a carrier picture to intake.conversation.job_id only (Some(job) => Hold::Take(conversation, job)), so a second job's picture text is stored on the first job; T718 needs it bound to the active job (order_dispatch::regular_place). web_dispatch.rs:160 photo_job reads the old photo_ask/photo_done keys for the first job only. Neither file is in T718's prompt (grep picture_text kit/prompts/T718.md: no match). Reviewer a220df5091fffd4a4 confirmed at head cda7035a2e; everything else r; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T718 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T996: E2e: failure; Ally: failure
Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing)
    + ]
      13 |   expect(ROUTES.length).toBeGreaterThan(0);
      14 |   const missing = ROUTES.filter((route) => !PAGE_STATES.some((state) => state.route === route));
    > 15 |   expect(missing, "routes with no entry in PAGE_STATES").toEqual([]);
         |                                                          ^
      16 | });
      17 |
      18 | for (const state of STATES_TO_CHECK) {
        at /home/runner/work/askhava/askhava/tests/a11y/axe_all_pages.spec.ts:15:58
    Error Context: test-results/a11y/axe_all_pages-A11Y-002-eve-0bf54-route-table-has-page-states-main/error-context.md
  1 failed
    [main] › tests/a11y/axe_all_pages.spec.ts:12:1 › A11Y-002: every GET route in the route table has page states 
  1 did not run
  1611 passed (10.3m)
##[error]Process completed with exit code 1.
E2e failed at step: The journeys (npx playwright test tests/e2e)
  ✘  153 [main] › tests/e2e/site_speed.spec.ts:210:1 › WEB-030: every .route( call of the site router is read, the home page among them; planted unread calls fail (11ms)
##[error]  1) [main] › tests/e2e/site_speed.spec.ts:210:1 › WEB-030: every .route( call of the site router is read, the home page among them; planted unread calls fail 
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T718 (since 2026-12-04T16:27:06Z, no attempt used; a plan change fixes it): outside ownership: app/intake/src/picture_text.rs, app/intake/src/web_dispatch.rs. picture_text.rs:200 binds a carrier picture to intake.conversation.job_id only (Some(job) => Hold::Take(conversation, job)), so a second job's picture text is stored on the first job; T718 needs it bound to the active job (order_dispatch::regular_place). web_dispatch.rs:160 photo_job reads the old photo_ask/photo_done keys for the first job only. Neither file is in T718's prompt (grep picture_text kit/prompts/T718.md: no match). Reviewer a220df5091fffd4a4 confirmed at head cda7035a2e; everything else reviewed OK, 50 T718 tests pass.
- Strict plan check red: 23 problem(s) on tasks still to run (+400 on DONE tasks); first: T704: stored context_pct 33% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T718 | intake: the dispatcher's steps 8 to 12 for a request's secon | BLOCKED | 1 | 47 min | 16:27Z | PLAN GAP: outside ownership: app/intake/src/picture_text.rs, app/intake/src/web_dispatch.rs. picture_text.rs:200 binds a |
| T996 | server and site: the guarded step-9 photo upload route on th | check_failed | 3 | 82 min | 15:22Z | PLAN GAP: outside ownership: tests/security/tests/auth_matrix.rs / tests/security/tests/auth_matrix.rs:~649 (td_sec_01)  |
| T999 | test: server fixtures open a job through begin_job so it is  | done | 1 | 57 min | 15:21Z |  |
| T998 | test: the remaining job-unsure vectors (two-job precedence,  | done | 1 | 36 min | 14:46Z |  |
| T993 | privacy and intake: carrier picture text fetches, then reval | done | 2 | 82 min | 13:26Z | Ci: failure; Coverage: failure; Lint and slow tests: failure / Coverage failed at step: Branch coverage (cargo llvm-cov  |
| T894 | intake: job texts and quote updates find a job's request onl | BLOCKED | 1 | 32 min | 12:24Z | PLAN GAP: outside ownership: tests/integration/tests/accepted_quote_email.rs, tests/integration/tests/connect_moves.rs,  |
| T723 | intake: a job type still unsure after "Which fits best?" get | done | 1 | 113 min | 12:10Z |  |
| T996 | server and site: the guarded step-9 photo upload route on th | BLOCKED | 2 | 5 min | 11:38Z |  |
| T899 | intake: an age stop holds even when the request already clos | done | 5 | 60 min | 11:14Z | review_missing on 4905a37c120b (D-3728): not proven reviewed or worker-made / (b) 7f6c989b27a1 T899: D-6540 describes TD |
| T993 | privacy and intake: carrier picture text fetches, then reval | check_failed | 1 | 2 h 19 min | 10:36Z |  |
| T875 | intake: the card, the raw-address path and LIST on the page | done | 2 | 57 min | 09:04Z | Reviewer 2 on head c7cdade960a1d6c263bef6ba6d00da1ae404d3a8: FINDINGS. Test-coverage (compliance/licensing), app/intake/ |
| T996 | server and site: the guarded step-9 photo upload route on th | check_failed | 1 | 81 min | 08:26Z |  |
| T875 | intake: the card, the raw-address path and LIST on the page | QUEUED | 1 | 57 min | 07:52Z |  |
| T899 | intake: an age stop holds even when the request already clos | check_failed | 4 | 59 min | 07:21Z |  |
| T859 | intake and site: photo upload on the chat page for a web req | done | 2 | 52 min | 06:18Z | Budget stop during the smoke-red fix round. Head 56da7ffe83 on claude/task/T859-web-photo-upload. Reviewer approved 320f |
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 3 | 76 min | 06:02Z |  |
| T899 | intake: an age stop holds even when the request already clos | QUEUED | 2 | 65 min | 04:33Z |  |
| T859 | intake and site: photo upload on the chat page for a web req | BLOCKED | 1 | 88 min | 04:26Z |  |
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 1 | 7 min | 03:05Z |  |
| T858 | intake: the web request answers the remaining question steps | done | 1 | 91 min | 02:12Z |  |
| T874 | intake: a page variant of the last question (first name and  | done | 3 | 2 h 32 min | 23:12Z | Budget stop. Reviewer finding: app/intake/src/conversation.rs coverage below 84.0 floor (generic stop_with and ask_name_ |
| T995 | server tests: TD-PRIV-21's masking check counts `0199` only  | done | 1 | 39 min | 21:30Z |  |

### Plan and harness merges on main
- 18:32Z Harness: re-point the stale sole-word CANCEL mutant after T873 (D-6523) (#1758)

## Progress (requirements verified)

**Requirements verified:** 437 of 736 (59.4%) · partial 290 · unstarted 9
**Tasks merged (throughput only):** 782 of 929

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 10 | 16 | 3 | 29 |
| businesses | 37 | 20 | 1 | 58 |
| calls | 18 | 7 | 0 | 25 |
| consent | 20 | 15 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 12 | 31 | 1 | 44 |
| job-cards | 16 | 8 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 26 | 2 | 0 | 28 |
| messaging | 25 | 20 | 0 | 45 |
| ops-recovery | 29 | 24 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 30 | 26 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 23 | 29 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 29 | 3 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-04T15:36:41Z (week)): week: 15.7M used, 178.3M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-19T18:27:17Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 425 of 464 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T749 (lease until 2026-12-04T19:06:44Z)
- lane 3: T894 (lease until 2026-12-04T19:26:39Z)

## Last usage reading
- {"task": "T718", "at": "2026-12-04T16:27:06Z", "output_tokens": 51515, "input_tokens": 199, "cache_read_input_tokens": 9081556, "cache_creation_input_tokens": 217902}
