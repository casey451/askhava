# Ask Hava build status

Updated 2026-12-01T12:54:38Z by runner 5ac40a3ddc22 (manual).

**Building: T893 in progress since 12:42Z; 733 of 873 done; week 64% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 733 of 873 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T893 claimed 12:42Z, lease until 15:42Z; lane 2: T919 claimed 12:44Z, lease until 15:45Z; lane 3: T941 claimed 11:53Z, lease until 15:19Z
- **Week:** 64% used, 64.5M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 12:46Z, 8 min before this update
- **Keeper:** last ran 12:32Z, next wake 15:22Z

## Needs attention
- BLOCKED T923: over budget: Budget stop after the fix round. Reviewer 1 finding (fixed in c833f0e74, not re-reviewed): app/intake/src/handlers.rs tell used language == Es as the Spanish switch (TR-15 incomplete); now reads the stored switch. Fix-round worker ran only text_send_path_review (7 pass); clippy, fmt --check, cargo test -p askhava-intake, other integration files and scripts/prehandin.sh were NOT run on the new head. Follow-ups: quote_updates.rs:384, closing.rs:258, address_wait.rs:124 have the same pattern (not T923's files).; split the task or fix the plan, then run `python3 -m runner --requeue T923 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 7 problem(s) on tasks still to run (+375 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T893 | intake: the web page's ZIP step checks the chat session befo | resync | 1 | 64 min | 12:29Z | merging main into the reviewed head conflicts in docs/architecture.md; a resync merges it in on this attempt (D-891) |
| T912 | intake: the INT-038 age check reads every own-school and gra | done | 2 | 66 min | 11:44Z | Reviewer 2 on head 0388b99f3b32010b00b3deafbf63b7522e3e9132 ended FINDINGS: / 1. app/intake/src/age_school.rs:87: a clau |
| T862 | privacy: the email she types in her own conversation is kept | BLOCKED | 3 | 46 min | 11:39Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | BLOCKED | 2 | 59 min | 11:10Z | Budget stop after the fix round. Reviewer 1 finding (fixed in c833f0e74, not re-reviewed): app/intake/src/handlers.rs te |
| T912 | intake: the INT-038 age check reads every own-school and gra | QUEUED | 1 | 39 min | 10:24Z |  |
| T929 | payments and portals: CR-MONEY M01, a saved card's fingerpri | done | 1 | 92 min | 09:41Z |  |
| T940 | tests: three pick text tests turn the stored Spanish switch  | done | 1 | 38 min | 09:24Z |  |
| T941 | tests: J3's safe-mode STOP step counts opt-outs and confirma | BLOCKED | 1 | 12 min | 09:03Z | PLAN GAP: outside ownership: kit/prompts/T941.md. The T941 edit rewrites tests/e2e/j3.ts:323 (`const mark = psql("SELECT |
| T919 | intake: the own-age stop keeps the lowest corrected tier and | BLOCKED | 4 | 64 min | 08:36Z | Second reviewer (head 2da652121e445298fcb2769b9ef259897066e043) FINDINGS: new missed stops (child passes as adult; main  |
| T937 | portals: CR-PORTALS P05 and P06, business step-up freshness  | done | 1 | 104 min | 07:36Z |  |
| T928 | stand-ins: the Stripe stand-in reports a card fingerprint on | done | 1 | 45 min | 07:28Z |  |
| T938 | portals: CR-PORTALS P04, owner sign-in and step-up never wai | done | 1 | 56 min | 06:24Z |  |
| T915 | Harness: signed synthetic MMS and a worker fetch confined to | done | 1 | 53 min | 06:03Z |  |
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 7 | 26 min | 05:39Z | PLAN GAP: tests/e2e/j3.ts:323-325 (owned by T118, T841, T847, T890; not T849) takes `mark` from the database's real time |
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
| T898 | intake: the INT-038 age check reads every own-age and school | done | 2 | 57 min | 16:46Z | Second reviewer (head 5ed57f061ff6e5aa60039ffefa03b0a4d6eea025) finding: app/intake/src/age.rs:601 (strict_end) and AFTE |
| T904 | runner (harness): the hand-off carries effort for the worker | done | 1 | 37 min | 16:19Z |  |
| T898 | intake: the INT-038 age check reads every own-age and school | QUEUED | 1 | 40 min | 15:38Z |  |
| T903 | runner (harness): the reviewer after a findings round review | done | 1 | 33 min | 14:55Z |  |
| T908 | runner (harness): a chance red in a test the task never touc | done | 1 | 36 min | 14:01Z |  |

### Plan and harness merges on main
- 12:54Z Plan: PF-NEXT8I fixes, T862 allowlist, T923 finish plan, STEPUP closed (D-6292 to D-6297) (#1649)
- 11:44Z Plan: T941 cites the J3 test, not the line it rewrites (D-6286) (#1646)
- 08:55Z Plan: T919 re-planned after attempt 4's review (boundary pins); T912 runs first (D-6275) (#1641)
- 05:58Z Plan: T941 counts J3's STOP by delta; T849 waits for it (D-6254) (#1636)
- 05:49Z Plan: T940 turns the Spanish switch on in three pick tests; T923 waits for it (D-6253) (#1635)
- 05:16Z Plan: T919 narrowed, T934, T925 V05, PF-NEXT8G/H, CR-PORTALS T935-T939 (D-6237 to D-6240, D-6246) (#1630)

## Progress (requirements verified)

**Requirements verified:** 380 of 736 (51.6%) · partial 347 · unstarted 9
**Tasks merged (throughput only):** 733 of 873

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 26 | 9 | 0 | 35 |
| ai | 8 | 18 | 3 | 29 |
| businesses | 26 | 31 | 1 | 58 |
| calls | 8 | 17 | 0 | 25 |
| consent | 15 | 20 | 0 | 35 |
| fees | 18 | 34 | 0 | 52 |
| intake | 11 | 32 | 1 | 44 |
| job-cards | 15 | 9 | 0 | 24 |
| licensing | 39 | 9 | 0 | 48 |
| lifecycle | 20 | 8 | 0 | 28 |
| messaging | 22 | 23 | 0 | 45 |
| ops-recovery | 23 | 30 | 1 | 54 |
| privacy | 6 | 25 | 0 | 31 |
| quiet-hours | 1 | 8 | 0 | 9 |
| quotes-pick | 31 | 25 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 16 | 36 | 3 | 55 |
| terms | 32 | 3 | 0 | 35 |
| website | 24 | 6 | 0 | 30 |
| wording | 29 | 3 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-01T12:31:14Z (week)): week: 129.5M used, 64.5M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-14T05:47:12Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 376 of 443 done
- stage 6: 0 of 78 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T893 (lease until 2026-12-01T15:42:47Z)
- lane 2: T919 (lease until 2026-12-01T15:45:38Z)
- lane 3: T941 (lease until 2026-12-01T15:19:49Z)

## Last usage reading
- {"task": "T893", "at": "2026-12-01T12:29:26Z", "output_tokens": 18733, "input_tokens": 95, "cache_read_input_tokens": 2514493, "cache_creation_input_tokens": 118589}
