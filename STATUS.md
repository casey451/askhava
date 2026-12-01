# Ask Hava build status

Updated 2026-12-01T17:42:29Z by runner 4ce33f5a6c46 (manual).

**Building: T916 in progress since 17:19Z; 738 of 873 done; week 66% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 738 of 873 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T916 claimed 17:19Z, lease until 20:35Z; lane 2: T920 claimed 17:23Z, lease until 20:41Z; lane 3: T824 claimed 16:34Z, lease until 20:07Z
- **Week:** 66% used, 60.2M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 17:41Z, 0 min before this update
- **Keeper:** last ran 16:43Z, next wake 19:40Z

## Needs attention
- BLOCKED T849: review_missing on 096b0b77d2e8 (D-3728): not proven reviewed or worker-made
(b) 00e55f1aa6e9 Merge main into claude/task/T849-clock-composition-a6 for the next attempt (D-583): no --worker-agent transcript holds Git's `[claude/task/T849-clock-composition-a8 <abbrev>]` line for it
(b) 9d301b03998d Merge main into claude/task/T849-clock-composition-a6 (runner update merge, D-620): no --worker-agent transcript holds Git's `[claude/task/T849-clock-composition-a8 <abbrev>]` line for it
(b) f87fc5c77629 Merge main into claude/task/T849-clock-composition-a6 (runner update merge, D-620): no --worker-agent transcript holds Git's `[claude/task/T849-clock-composition-a8 <abbrev>]` line for it
(b) 0823adee1617 T849: T915's prompt regenerated for lib.rs's moved line; attempt 6 logged (D-5905): no --worker-agent transcript holds Git's `[claude/task/T849-clock-composition-a8 <abbrev>]` line for it
(b) 1f7ba50e95c8 T849: the e2e web binary serves J1/J2 business time from the test-control clock (D-5836, D-5902 to D-5904): no --worker-agent transcript holds Git's `[claude/task/T849-clock-composition-a8 <abbrev>]` line for it
- BLOCKED T862: Ci: failure; Coverage: cancelled
Coverage failed at step: Branch coverage (cargo llvm-cov on the pinned nightly)
test td_pick_71_web_chat_never_picks ... ok
test td_pick_71_two_jobs_ready_ask_which ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.28s
     Running tests/voice_confirm_line.rs (target/llvm-cov-target/debug/build/askhava-server/87ee67a0ebe8fe1b/out/voice_confirm_line-87ee67a0ebe8fe1b)
running 6 tests
test td_call_17_a_closed_read_back_line_connects_nobody ... ok
test td_call_17_a_line_opened_after_the_read_back_is_never_connected ... ok
test td_call_17_a_resent_read_back_turn_reads_back_the_bound_line ... ok
test td_call_17_a_line_no_longer_the_callers_business_connects_nobody ... ok
test td_call_17_a_try_that_read_nothing_back_connects_nobody ... ok
test td_call_17_the_confirm_connects_exactly_the_line_read_back ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.06s
     Running tests/web_chat_after_code.rs (target/llvm-cov-target/debug/build/askhava-server/d308e3c918ebaf7a/out/web_chat_after_code-d308e3c918ebaf7a)
running 4 tests
##[error]The operation was canceled.
Ci failed at step: All five jobs passed
Checks: success, Lint and slow tests: success, Python: success, Coverage: cancelled, E2e: success
##[error]Process completed with exit code 1.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 8 problem(s) on tasks still to run (+376 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T902 | runner (harness): the gate skips the auto-merge wait when th | done | 1 | 46 min | 16:30Z |  |
| T862 | privacy: the email she types in her own conversation is kept | check_failed | 4 | 58 min | 16:14Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 8 | 46 min | 15:27Z | PLAN GAP: tests/e2e/j3.ts:323-325 (owned by T118, T841, T847, T890; not T849) takes `mark` from the database's real time |
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | done | 3 | 63 min | 15:13Z | Budget stop after the fix round. Reviewer 1 finding (fixed in c833f0e74, not re-reviewed): app/intake/src/handlers.rs te |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | done | 5 | 100 min | 14:25Z | Second reviewer (head 2da652121e445298fcb2769b9ef259897066e043) FINDINGS: new missed stops (child passes as adult; main  |
| T893 | intake: the web page's ZIP step checks the chat session befo | done | 1 | 51 min | 13:34Z |  |
| T941 | tests: J3's safe-mode STOP step counts opt-outs and confirma | done | 2 | 64 min | 12:57Z | PLAN GAP: outside ownership: kit/prompts/T941.md. The T941 edit rewrites tests/e2e/j3.ts:323 (`const mark = psql("SELECT |
| T893 | intake: the web page's ZIP step checks the chat session befo | resync | 1 | 64 min | 12:29Z |  |
| T912 | intake: the INT-038 age check reads every own-school and gra | done | 2 | 66 min | 11:44Z | Reviewer 2 on head 0388b99f3b32010b00b3deafbf63b7522e3e9132 ended FINDINGS: / 1. app/intake/src/age_school.rs:87: a clau |
| T862 | privacy: the email she types in her own conversation is kept | BLOCKED | 3 | 46 min | 11:39Z |  |
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | BLOCKED | 2 | 59 min | 11:10Z |  |
| T912 | intake: the INT-038 age check reads every own-school and gra | QUEUED | 1 | 39 min | 10:24Z |  |
| T929 | payments and portals: CR-MONEY M01, a saved card's fingerpri | done | 1 | 92 min | 09:41Z |  |
| T940 | tests: three pick text tests turn the stored Spanish switch  | done | 1 | 38 min | 09:24Z |  |
| T941 | tests: J3's safe-mode STOP step counts opt-outs and confirma | BLOCKED | 1 | 12 min | 09:03Z |  |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 4 | 64 min | 08:36Z |  |
| T937 | portals: CR-PORTALS P05 and P06, business step-up freshness  | done | 1 | 104 min | 07:36Z |  |
| T928 | stand-ins: the Stripe stand-in reports a card fingerprint on | done | 1 | 45 min | 07:28Z |  |
| T938 | portals: CR-PORTALS P04, owner sign-in and step-up never wai | done | 1 | 56 min | 06:24Z |  |
| T915 | Harness: signed synthetic MMS and a worker fetch confined to | done | 1 | 53 min | 06:03Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 7 | 26 min | 05:39Z |  |
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | BLOCKED | 1 | 39 min | 05:15Z |  |
| T915 | Harness: signed synthetic MMS and a worker fetch confined to | resync | 1 | 64 min | 05:00Z |  |
| T927 | quotes: CR-MONEY M02, the quote writer takes the job lock be | done | 1 | 52 min | 04:32Z |  |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 3 | 41 min | 03:02Z |  |
| T922 | messaging, intake and server: CR-TEXT-RULES consent and opt- | done | 2 | 91 min | 02:57Z | review_missing on fa1a3f0a3477 (D-3728): not proven reviewed or worker-made / (b) c6c83ebd1016 T922 review: D-6217 state |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | QUEUED | 2 | 46 min | 02:07Z |  |
| T862 | privacy: the email she types in her own conversation is kept | QUEUED | 2 | 73 min | 01:11Z |  |
| T922 | messaging, intake and server: CR-TEXT-RULES consent and opt- | QUEUED | 1 | 57 min | 00:06Z |  |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 1 | 2 min | 22:59Z |  |
| T921 | runner (harness): fail closed on sensitive or unknown review | done | 1 | 50 min | 22:25Z |  |
| T918 | intake: the own-age stop never panics on a cut-off sentence  | done | 1 | 62 min | 21:55Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | check_failed | 6 | 75 min | 20:43Z |  |
| T917 | privacy: the scrubber's age guard never lets a phone or addr | done | 2 | 90 min | 20:12Z | Reviewer 2 on head 01222a4bc7afb6c4a84712392fa72ad423ae249f: both earlier findings fixed, but two new findings: / 1. app |
| T890 | e2e (harness): j1_homeowner in `late`, `ownerSql` dated at ` | done | 1 | 83 min | 19:00Z |  |
| T917 | privacy: the scrubber's age guard never lets a phone or addr | QUEUED | 1 | 66 min | 18:32Z |  |

### Plan and harness merges on main
- 12:54Z Plan: PF-NEXT8I fixes, T862 allowlist, T923 finish plan, STEPUP closed (D-6292 to D-6297) (#1649)
- 11:44Z Plan: T941 cites the J3 test, not the line it rewrites (D-6286) (#1646)
- 08:55Z Plan: T919 re-planned after attempt 4's review (boundary pins); T912 runs first (D-6275) (#1641)
- 05:58Z Plan: T941 counts J3's STOP by delta; T849 waits for it (D-6254) (#1636)
- 05:49Z Plan: T940 turns the Spanish switch on in three pick tests; T923 waits for it (D-6253) (#1635)
- 05:16Z Plan: T919 narrowed, T934, T925 V05, PF-NEXT8G/H, CR-PORTALS T935-T939 (D-6237 to D-6240, D-6246) (#1630)
- 03:11Z Plan: three lanes (D-6193; Casey: Yes) (#1610)
- 02:58Z Plan: TESTS-18/19 drafts wired into T927, T929, T930, T931, T932 (D-6226) (#1628)
- 02:41Z Plan: CR-MONEY/CR-COMMS fix tasks T927-T933 (D-6225) (#1626)
- 02:08Z Plan: TESTS-16/17 journey drafts wired into T532, T852, T853, T533, T119 (D-6224) (#1625)
- 01:40Z Plan: TESTS-14/15 drafts wired into T823, T863, T876, T901, T548, T120 (D-6223) (#1624)
- 01:25Z Plan: tests-first drafts wired into 36 tasks (D-6209, D-6200, D-6221; replaces #1619, #1614) (#1623)
- 00:52Z plan: CR-VAULT review tasks T924, T925, T926 (D-6194) (#1612)
- 00:36Z Plan: T849 lists D-6207/D-6208 for its plan-fix requeue (#1617)
- 00:16Z Plan: T919 plan fix, owns T918's missed-forms test (D-6215) (#1621)
- 21:59Z Plan: T920 drops its line cite into the shared lib.rs; T849 plan fix (D-6207) (#1615)
- 20:10Z Plan: T922, T923 texting-rule fixes, vectors first (D-6192) (#1609)
- 19:47Z Plan: T918, T919, T921 in claim_first right after T917 (D-6191) (#1608)
- 19:37Z Plan: AGEFIX T918/T919 (D-6186); DRAFTS-16 + T920 (D-6187); T921 (D-6188); D-6189 (#1606)
- 17:49Z Plan: delta re-review on (D-6173); T917 acceptance fixes (D-6174); TOKEN-STUDY rulings (D-6175) (#1603)

## Progress (requirements verified)

**Requirements verified:** 309 of 736 (42.0%) · partial 418 · unstarted 9
**Tasks merged (throughput only):** 738 of 873

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 18 | 17 | 0 | 35 |
| ai | 7 | 19 | 3 | 29 |
| businesses | 20 | 37 | 1 | 58 |
| calls | 7 | 18 | 0 | 25 |
| consent | 12 | 23 | 0 | 35 |
| fees | 18 | 34 | 0 | 52 |
| intake | 10 | 33 | 1 | 44 |
| job-cards | 11 | 13 | 0 | 24 |
| licensing | 29 | 19 | 0 | 48 |
| lifecycle | 18 | 10 | 0 | 28 |
| messaging | 22 | 23 | 0 | 45 |
| ops-recovery | 16 | 37 | 1 | 54 |
| privacy | 5 | 26 | 0 | 31 |
| quiet-hours | 2 | 7 | 0 | 9 |
| quotes-pick | 25 | 31 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 8 | 44 | 3 | 55 |
| terms | 28 | 7 | 0 | 35 |
| website | 16 | 14 | 0 | 30 |
| wording | 27 | 5 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-01T16:42:52Z (week)): week: 133.8M used, 60.2M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-14T11:50:02Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 381 of 443 done
- stage 6: 0 of 78 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T916 (lease until 2026-12-01T20:35:06Z)
- lane 2: T920 (lease until 2026-12-01T20:41:09Z)
- lane 3: T824 (lease until 2026-12-01T20:07:30Z)

## Last usage reading
- {"task": "T902", "at": "2026-12-01T16:30:04Z", "cache_read_input_tokens": 2561319, "output_tokens": 27070, "cache_creation_input_tokens": 111634, "input_tokens": 93}
