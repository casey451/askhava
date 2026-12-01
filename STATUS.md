# Ask Hava build status

Updated 2026-12-01T05:41:43Z by runner 00e55f1aa6e9 (actions).

**Building: T938 in progress since 05:28Z; 726 of 871 done; week 62% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 726 of 871 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 2: T938 claimed 05:28Z, lease until 08:35Z; lane 3: T915 claimed 05:10Z, lease until 08:32Z
- **Week:** 62% used, 68.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 05:41Z, 0 min before this update
- **Keeper:** last ran 05:17Z, next wake 05:37Z

## Needs attention
- BLOCKED T849: plan gap reported: PLAN GAP: tests/e2e/j3.ts:323-325 (owned by T118, T841, T847, T890; not T849) takes `mark` from the database's real time (clock_timestamp()), but with T849's clock change (D-5836) the inbound STOP in tests/e2e/j1_homeowner.spec.ts:338 (after the clock was advanced at :219) is stored at the advanced test clock, about 10 hours ahead of real time. j3_operator.spec.ts (late, after j1, D-5955) then counts 2 opt-outs at or after mark instead of 1. Evidence: full e2e on a fresh database, 256 passed, 1 failed: [late] j3_operator.spec.ts:24 step 5, j3.ts:325 Expected "1" Received "2". Smallest plan cha; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T849 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T923: plan gap reported: PLAN GAP: outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/integration/tests/pick_moved_text.rs
TXT-039 (docs/spec/messaging.md:43) says a homeowner text uses the English template while the stored Spanish switch is off. The three tests expect Spanish job texts without turning the stored switch on (pick_ended.rs:344-369, pick_lapsed_email.rs:387, pick_moved_text.rs:438-441). They passed on main only because of defect TR-15. The T923 goal requires the TR-15 fix, and T923 owns none of them (owners: T328/T471, T446/T599, T471). Run on th; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T923 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T923 (since 2026-12-01T05:15:49Z, no attempt used; a plan change fixes it): outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/integration/tests/pick_moved_text.rs
- Strict plan check red: 9 problem(s) on tasks still to run (+369 on DONE tasks); first: T923: stored context_pct 37% but it measures 42%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 7 | 26 min | 05:39Z | PLAN GAP: tests/e2e/j3.ts:323-325 (owned by T118, T841, T847, T890; not T849) takes `mark` from the database's real time |
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | BLOCKED | 1 | 39 min | 05:15Z | PLAN GAP: outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/ |
| T915 | Harness: signed synthetic MMS and a worker fetch confined to | resync | 1 | 64 min | 05:00Z | merging main into the reviewed head conflicts in kit/prompts/T915.md; a resync merges it in on this attempt (D-891) |
| T927 | quotes: CR-MONEY M02, the quote writer takes the job lock be | done | 1 | 52 min | 04:32Z |  |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 3 | 41 min | 03:02Z | Second reviewer (head 2da652121e445298fcb2769b9ef259897066e043) FINDINGS: new missed stops (child passes as adult; main  |
| T922 | messaging, intake and server: CR-TEXT-RULES consent and opt- | done | 2 | 91 min | 02:57Z | review_missing on fa1a3f0a3477 (D-3728): not proven reviewed or worker-made / (b) c6c83ebd1016 T922 review: D-6217 state |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | QUEUED | 2 | 46 min | 02:07Z |  |
| T862 | privacy: the email she types in her own conversation is kept | QUEUED | 2 | 73 min | 01:11Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T922 | messaging, intake and server: CR-TEXT-RULES consent and opt- | QUEUED | 1 | 57 min | 00:06Z |  |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 1 | 2 min | 22:59Z |  |
| T921 | runner (harness): fail closed on sensitive or unknown review | done | 1 | 50 min | 22:25Z |  |
| T918 | intake: the own-age stop never panics on a cut-off sentence  | done | 1 | 62 min | 21:55Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | check_failed | 6 | 75 min | 20:43Z |  |
| T917 | privacy: the scrubber's age guard never lets a phone or addr | done | 2 | 90 min | 20:12Z | Reviewer 2 on head 01222a4bc7afb6c4a84712392fa72ad423ae249f: both earlier findings fixed, but two new findings: / 1. app |
| T890 | e2e (harness): j1_homeowner in `late`, `ownerSql` dated at ` | done | 1 | 83 min | 19:00Z |  |
| T917 | privacy: the scrubber's age guard never lets a phone or addr | QUEUED | 1 | 66 min | 18:32Z |  |
| T898 | intake: the INT-038 age check reads every own-age and school | done | 2 | 57 min | 16:46Z | Second reviewer (head 5ed57f061ff6e5aa60039ffefa03b0a4d6eea025) finding: app/intake/src/age.rs:601 (strict_end) and AFTE |
| T904 | runner (harness): the hand-off carries effort for the worker | done | 1 | 37 min | 16:19Z |  |
| T898 | intake: the INT-038 age check reads every own-age and school | QUEUED | 1 | 40 min | 15:38Z |  |
| T903 | runner (harness): the reviewer after a findings round review | done | 1 | 33 min | 14:55Z |  |
| T908 | runner (harness): a chance red in a test the task never touc | done | 1 | 36 min | 14:01Z |  |
| T888 | runner (harness): the runner runs E2e and Ally at hand-in wh | done | 1 | 69 min | 12:23Z |  |
| T911 | privacy: the street, house and code scans never cross a sent | done | 1 | 71 min | 10:35Z |  |
| T914 | runner (harness): a merged pull request's run hands over to  | done | 1 | 35 min | 08:43Z |  |
| T905 | privacy: the scrubber never cuts a stated age after "I'm" as | done | 1 | 58 min | 07:27Z |  |

### Plan and harness merges on main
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
- 15:52Z Plan: DRAFTS-12/13 wired, T915/T916/T917 added, T898 retry findings (D-6157 to D-6166) (#1599)
- 13:16Z Plan: two lanes (D-6144); DRAFTS-10 and DRAFTS-11 wired (D-6145, D-6146) (#1598)
- 06:51Z Plan: clear T914's plan gap by dropping D-723 and D-2007 from its decisions (D-6128) (#1592)

## Progress (requirements verified)

**Requirements verified:** 442 of 736 (60.1%) · partial 285 · unstarted 9
**Tasks merged (throughput only):** 726 of 865

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 30 | 5 | 0 | 35 |
| ai | 9 | 17 | 3 | 29 |
| businesses | 30 | 27 | 1 | 58 |
| calls | 9 | 16 | 0 | 25 |
| consent | 19 | 16 | 0 | 35 |
| fees | 19 | 33 | 0 | 52 |
| intake | 11 | 32 | 1 | 44 |
| job-cards | 16 | 8 | 0 | 24 |
| licensing | 40 | 8 | 0 | 48 |
| lifecycle | 21 | 7 | 0 | 28 |
| messaging | 24 | 21 | 0 | 45 |
| ops-recovery | 37 | 16 | 1 | 54 |
| privacy | 10 | 21 | 0 | 31 |
| quiet-hours | 2 | 7 | 0 | 9 |
| quotes-pick | 35 | 21 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 25 | 27 | 3 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 31 | 1 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-01T05:16:34Z (week)): week: 126.0M used, 68.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-13T23:30:34Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 369 of 441 done
- stage 6: 0 of 78 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T938 (lease until 2026-12-01T08:35:16Z)
- lane 3: T915 (lease until 2026-12-01T08:32:29Z)

## Last usage reading
- {"task": "T849", "at": "2026-12-01T05:39:24Z", "input_tokens": 94, "cache_creation_input_tokens": 79813, "cache_read_input_tokens": 2015687, "output_tokens": 15047}
