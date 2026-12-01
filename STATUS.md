# Ask Hava build status

Updated 2026-12-01T08:51:13Z by runner f8d5eeb47838 (actions).

**Building: T940 in progress since 08:45Z; 730 of 873 done; week 63% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 730 of 873 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T940 claimed 08:45Z, lease until 11:50Z; lane 2: T941 claimed 08:50Z, lease until 11:50Z; lane 3: T929 claimed 08:09Z, lease until 11:43Z
- **Week:** 63% used, 67.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 08:50Z, 0 min before this update
- **Keeper:** last ran 08:39Z, next wake 08:59Z

## Needs attention
- BLOCKED T919: Second reviewer (head 6ef530b6a3a4224897743b50a995de5b01d98e54) FINDINGS: monotonic rule broken, some own-age stops on main lost.
age.rs:904 the new months(number(t, end + 1)) branch in read_unit with the strict boundary check at age.rs:682 in claim: word months ("three months") now read past old/de edad, so in a strict-boundary context (cut after I'm/im with no strong lead, or the I have lead) the boundary runs on the word after old; a non-boundary word loses the stop.
Under13 on main, None on head (directly and after scrub): "I'm [removed] 12 years and three months old looking for a plumber"; "I'm [removed] twelve years and three months old looking for a plumber"; "I'm [removed] 12 yo and three months old looking for a plumber"; "I have 12 years of age and three months old looking for a plumber"; "I have 12 años and three months de edad looking for a plumber"; "im [removed] 10 anos and three months de edad xyz". About 6,384 less protective results in a 593k differential, all from this one cause.
Fix: keep main's boundary too (read_unit also returns the end before the tail, or claim accepts the strict boundary at either end when the form is not open). Add these rows as stop pins, directly and after scrub.
Prior round's finding (tengo ... meses old) is fixed. but|pero with actually|really|en realidad in any pairing (D-6210) judged correct.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 7 problem(s) on tasks still to run (+374 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 4 | 64 min | 08:36Z | Second reviewer (head 2da652121e445298fcb2769b9ef259897066e043) FINDINGS: new missed stops (child passes as adult; main  |
| T937 | portals: CR-PORTALS P05 and P06, business step-up freshness  | done | 1 | 104 min | 07:36Z |  |
| T928 | stand-ins: the Stripe stand-in reports a card fingerprint on | done | 1 | 45 min | 07:28Z |  |
| T938 | portals: CR-PORTALS P04, owner sign-in and step-up never wai | done | 1 | 56 min | 06:24Z |  |
| T915 | Harness: signed synthetic MMS and a worker fetch confined to | done | 1 | 53 min | 06:03Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 7 | 26 min | 05:39Z | PLAN GAP: tests/e2e/j3.ts:323-325 (owned by T118, T841, T847, T890; not T849) takes `mark` from the database's real time |
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | BLOCKED | 1 | 39 min | 05:15Z | PLAN GAP: outside ownership: tests/integration/tests/pick_ended.rs, tests/integration/tests/pick_lapsed_email.rs, tests/ |
| T915 | Harness: signed synthetic MMS and a worker fetch confined to | resync | 1 | 64 min | 05:00Z |  |
| T927 | quotes: CR-MONEY M02, the quote writer takes the job lock be | done | 1 | 52 min | 04:32Z |  |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 3 | 41 min | 03:02Z |  |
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

### Plan and harness merges on main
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
- 15:52Z Plan: DRAFTS-12/13 wired, T915/T916/T917 added, T898 retry findings (D-6157 to D-6166) (#1599)
- 13:16Z Plan: two lanes (D-6144); DRAFTS-10 and DRAFTS-11 wired (D-6145, D-6146) (#1598)

## Progress (requirements verified)

**Requirements verified:** 431 of 736 (58.6%) · partial 296 · unstarted 9
**Tasks merged (throughput only):** 730 of 873

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 9 | 17 | 3 | 29 |
| businesses | 30 | 27 | 1 | 58 |
| calls | 9 | 16 | 0 | 25 |
| consent | 19 | 16 | 0 | 35 |
| fees | 17 | 35 | 0 | 52 |
| intake | 11 | 32 | 1 | 44 |
| job-cards | 15 | 9 | 0 | 24 |
| licensing | 40 | 8 | 0 | 48 |
| lifecycle | 21 | 7 | 0 | 28 |
| messaging | 24 | 21 | 0 | 45 |
| ops-recovery | 36 | 17 | 1 | 54 |
| privacy | 8 | 23 | 0 | 31 |
| quiet-hours | 2 | 7 | 0 | 9 |
| quotes-pick | 35 | 21 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 21 | 31 | 3 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 31 | 1 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-01T08:38:48Z (week)): week: 127.0M used, 67.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-14T00:08:30Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 373 of 443 done
- stage 6: 0 of 78 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T940 (lease until 2026-12-01T11:50:20Z)
- lane 2: T941 (lease until 2026-12-01T11:50:55Z)
- lane 3: T929 (lease until 2026-12-01T11:43:30Z)

## Last usage reading
- {"task": "T919", "at": "2026-12-01T08:36:39Z", "input_tokens": 244, "output_tokens": 85289, "cache_read_input_tokens": 8129210, "cache_creation_input_tokens": 269605}
