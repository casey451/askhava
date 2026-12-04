# Ask Hava build status

Updated 2026-12-04T08:27:07Z by runner bec18d842d79 (actions).

**Building: T993 in progress since 08:17Z; 776 of 926 done; week 4% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 776 of 926 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T993 claimed 08:17Z, lease until 11:23Z; lane 2: T875 claimed 08:07Z, lease until 11:26Z
- **Week:** 4% used, 183.1M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 08:26Z, 0 min before this update
- **Keeper:** last ran 07:56Z, next wake 08:16Z

## Needs attention
- BLOCKED T899: Ci: failure; Lint and slow tests: failure
Lint and slow tests failed at step: Migrations and offline query data (stale .sqlx fails, D-488)
    Checking askhava-ai v0.1.0 (/home/runner/work/askhava/askhava/app/ai)
    Checking askhava-businesses v0.1.0 (/home/runner/work/askhava/askhava/app/businesses)
    Checking askhava-recovery v0.1.0 (/home/runner/work/askhava/askhava/app/recovery)
    Checking askhava-calls v0.1.0 (/home/runner/work/askhava/askhava/app/calls)
    Checking askhava-quotes v0.1.0 (/home/runner/work/askhava/askhava/app/quotes)
    Checking askhava-picks v0.1.0 (/home/runner/work/askhava/askhava/app/picks)
    Checking askhava-intake v0.1.0 (/home/runner/work/askhava/askhava/app/intake)
    Checking askhava-site v0.1.0 (/home/runner/work/askhava/askhava/app/site)
    Checking askhava-portals v0.1.0 (/home/runner/work/askhava/askhava/app/portals)
    Checking askhava-server v0.1.0 (/home/runner/work/askhava/askhava/app/server)
    Finished `dev` profile [unoptimized] target(s) in 2m 06s
warning: the following packages contain code that will be rejected by a future version of Rust: proc-macro-error2 v2.0.1
note: to see what the problems were, use the option `--future-incompat-report`, or run `cargo report future-incompatibilities --id 1`
error: prepare check failed: one or more query files differ (query-e32ad02936b1380203948e68f1608c0319d15af9f4e02844bf2c8fc620a0445b.json); you should re-run sqlx prepare
##[error]Process completed with exit code 1.
Ci failed at
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 26 problem(s) on tasks still to run (+395 on DONE tasks); first: T704: stored context_pct 33% but it measures 38%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T996 | server and site: the guarded step-9 photo upload route on th | MERGE_PENDING | 1 | 81 min | 08:26Z |  |
| T875 | intake: the card, the raw-address path and LIST on the page | QUEUED | 1 | 57 min | 07:52Z | Reviewer 2 on head c7cdade960a1d6c263bef6ba6d00da1ae404d3a8: FINDINGS. Test-coverage (compliance/licensing), app/intake/ |
| T899 | intake: an age stop holds even when the request already clos | check_failed | 4 | 59 min | 07:21Z | review_missing on 4905a37c120b (D-3728): not proven reviewed or worker-made / (b) 7f6c989b27a1 T899: D-6540 describes TD |
| T859 | intake and site: photo upload on the chat page for a web req | done | 2 | 52 min | 06:18Z | Budget stop during the smoke-red fix round. Head 56da7ffe83 on claude/task/T859-web-photo-upload. Reviewer approved 320f |
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 3 | 76 min | 06:02Z |  |
| T899 | intake: an age stop holds even when the request already clos | QUEUED | 2 | 65 min | 04:33Z |  |
| T859 | intake and site: photo upload on the chat page for a web req | BLOCKED | 1 | 88 min | 04:26Z |  |
| T899 | intake: an age stop holds even when the request already clos | BLOCKED | 1 | 7 min | 03:05Z |  |
| T858 | intake: the web request answers the remaining question steps | done | 1 | 91 min | 02:12Z |  |
| T874 | intake: a page variant of the last question (first name and  | done | 3 | 2 h 32 min | 23:12Z | Budget stop. Reviewer finding: app/intake/src/conversation.rs coverage below 84.0 floor (generic stop_with and ask_name_ |
| T995 | server tests: TD-PRIV-21's masking check counts `0199` only  | done | 1 | 39 min | 21:30Z |  |
| T874 | intake: a page variant of the last question (first name and  | BLOCKED | 2 | 4 h 14 min | 14:54Z |  |
| T874 | intake: a page variant of the last question (first name and  | check_failed | 1 | 64 min | 09:12Z |  |
| T966 | Sentinel Rust router panic, log/Sentry and AI transport proo | done | 2 | 75 min | 08:34Z | Reviewer 2 (head b96bd52c36980bcf2de7e2b2425d654c391cc1fc) FINDINGS: app/server/tests/sentinel.rs:198-206 passes sentry_ |

### Plan and harness merges on main
- 18:32Z Harness: re-point the stale sole-word CANCEL mutant after T873 (D-6523) (#1758)

## Progress (requirements verified)

**Requirements verified:** 436 of 736 (59.2%) · partial 291 · unstarted 9
**Tasks merged (throughput only):** 776 of 926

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
| security | 22 | 30 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 29 | 3 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-04T07:55:31Z (week)): week: 10.9M used, 183.1M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-19T13:43:01Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 419 of 462 done
- stage 6: 0 of 112 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T993 (lease until 2026-12-04T11:23:11Z)
- lane 2: T875 (lease until 2026-12-04T11:26:07Z)

## Last usage reading
- {"task": "T996", "at": "2026-12-04T08:26:06Z", "input_tokens": 112, "cache_read_input_tokens": 3699939, "output_tokens": 26808, "cache_creation_input_tokens": 141490}
