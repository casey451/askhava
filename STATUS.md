# Ask Hava build status

Updated 2026-12-01T05:15:50Z by runner f0bb70e8fa58 (actions).

**Building: T849 in progress since 05:13Z; 726 of 865 done; week 62% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 726 of 865 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T849 claimed 05:13Z, lease until 08:14Z; lane 3: T915 claimed 05:10Z, lease until 08:10Z
- **Week:** 62% used, 67.8M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 05:15Z, 0 min before this update
- **Keeper:** last ran 05:03Z, next wake 07:50Z

## Needs attention
- BLOCKED T923: plan gap reported: PLAN GAP: outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/integration/tests/pick_moved_text.rs
TXT-039 (docs/spec/messaging.md:43) says a homeowner text uses the English template while the stored Spanish switch is off. The three tests expect Spanish job texts without turning the stored switch on (pick_ended.rs:344-369, pick_lapsed_email.rs:387, pick_moved_text.rs:438-441). They passed on main only because of defect TR-15. The T923 goal requires the TR-15 fix, and T923 owns none of them (owners: T328/T471, T446/T599, T471). Run on th; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T923 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T919: Reviewer after fix round (head 15cd2749977271ffcfb3faeb250c3803bb449f0d) FINDINGS: new missed stops (child passes as adult; main stops, branch returns None).
1 age.rs:978-986 possessive: any 's plus a word other than old counts as possessive even after a bare unit: "I'm 12 year's pls help", "I'm 12yr's and alone", "I'm 12 year's and my mom is at work", "I'm 12 years's and alone" now None (main Under13). Rulings need 's plus a noun; treat as possessive only after a full unit (12-year-old's, 15yo's) or after a bare unit only when a/an precedes the number.
2 age.rs:918-930 range: dash then smaller count and away drops own age: "I'm 12 - 3 days away from my birthday", "I'm 12 – 2 weeks away from turning 13", "I'm 12 - 2 months away from being 13" now None (main Under13). A smaller-count range needs away at end of text or before . ? !, not followed by from.
3 age.rs:1068-1091 calendar: "I turned 12 on the fourth of july", "on the first", "on weds", "on cinco de mayo" now None (main Under13). Accept ordinal words first to thirty-first (after the or not) and add weds to DAYS.
Each fix needs a stop row in age_stop_review_false_stops.rs, direct and after the scrub. Also owned files total about 645 changed lines vs the 600 cap.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T923 (since 2026-12-01T05:15:49Z, no attempt used; a plan change fixes it): outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/integration/tests/pick_moved_text.rs
- Strict plan check red: 7 problem(s) on tasks still to run (+373 on DONE tasks); first: T923: measures 46% of the window, over its 45% limit; trim its reads or split it

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | BLOCKED | 1 | 39 min | 05:15Z | PLAN GAP: outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/ |
| T915 | Harness: signed synthetic MMS and a worker fetch confined to | resync | 1 | 64 min | 05:00Z | merging main into the reviewed head conflicts in kit/prompts/T915.md; a resync merges it in on this attempt (D-891) |
| T927 | quotes: CR-MONEY M02, the quote writer takes the job lock be | done | 1 | 52 min | 04:32Z |  |
| T919 | intake: the own-age stop stops purging adults on non-age num | BLOCKED | 3 | 41 min | 03:02Z | Second reviewer (head 2da652121e445298fcb2769b9ef259897066e043) FINDINGS: new missed stops (child passes as adult; main  |
| T922 | messaging, intake and server: CR-TEXT-RULES consent and opt- | done | 2 | 91 min | 02:57Z | review_missing on fa1a3f0a3477 (D-3728): not proven reviewed or worker-made / (b) c6c83ebd1016 T922 review: D-6217 state |
| T919 | intake: the own-age stop stops purging adults on non-age num | QUEUED | 2 | 46 min | 02:07Z |  |
| T862 | privacy: the email she types in her own conversation is kept | QUEUED | 2 | 73 min | 01:11Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T922 | messaging, intake and server: CR-TEXT-RULES consent and opt- | QUEUED | 1 | 57 min | 00:06Z |  |
| T919 | intake: the own-age stop stops purging adults on non-age num | BLOCKED | 1 | 2 min | 22:59Z |  |
| T921 | runner (harness): fail closed on sensitive or unknown review | done | 1 | 50 min | 22:25Z |  |
| T918 | intake: the own-age stop never panics on a cut-off sentence  | done | 1 | 62 min | 21:55Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | check_failed | 6 | 75 min | 20:43Z | PLAN GAP: tests/e2e/j1_homeowner.spec.ts:302 (not owned by T849; the per-IP limit is in app/portals/src/pick_flow.rs:846 |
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
- Pacing (session_reading 2026-12-01T05:02:20Z (week)): week: 126.2M used, 67.8M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-13T19:30:44Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 369 of 437 done
- stage 6: 0 of 76 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T849 (lease until 2026-12-01T08:14:16Z)
- lane 3: T915 (lease until 2026-12-01T08:10:30Z)

## Last usage reading
- {"task": "T923", "at": "2026-12-01T05:15:49Z", "output_tokens": 62362, "cache_creation_input_tokens": 207494, "cache_read_input_tokens": 12524397, "input_tokens": 224}
