# Ask Hava build status

Updated 2026-12-01T11:40:42Z by runner c84e279ab9ea (actions).

**Building: T893 in progress since 11:24Z; 732 of 873 done; week 64% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 732 of 873 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 1: T893 claimed 11:24Z, lease until 14:36Z; lane 2: T912 claimed 10:37Z, lease until 14:15Z
- **Week:** 64% used, 63.8M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 11:39Z, 1 min before this update
- **Keeper:** last ran 11:12Z, next wake 11:32Z

## Needs attention
- BLOCKED T862: Reviewer 3 on head c84e279ab9ea4ee1db7e87365f5b18f67b5f3bb3: inch-mark and reported-speech fixes confirmed. New finding: app/privacy/src/conversation_email.rs:63-84 and :177-180 reported-speech guard is a closed verb list checked only on the cue's own line; these still store a third-party address: "The shop emailed me: my email is shop@example.com"; "El taller me envió: mi correo es taller@example.com"; "The plumber said\nmy email is joe@example.com"; "Joe: my email is joe@example.com"; "He sent this: my email is shop@example.com"; "The shop's text: my email is shop@example.com"; "My son asked me to add his: my email is kid@example.com". Fix: check speech verbs across the whole message before the cue (add emailed, messaged, sent, asked, envió, mandó, puso), or refuse a cue after any word ending in ':' (changes the "Reach me here: my email is" case; log in docs/decisions.md); add probes to no_other_address_is_taken and the integration tests.
- BLOCKED T923: over budget: Budget stop after the fix round. Reviewer 1 finding (fixed in c833f0e74, not re-reviewed): app/intake/src/handlers.rs tell used language == Es as the Spanish switch (TR-15 incomplete); now reads the stored switch. Fix-round worker ran only text_send_path_review (7 pass); clippy, fmt --check, cargo test -p askhava-intake, other integration files and scripts/prehandin.sh were NOT run on the new head. Follow-ups: quote_updates.rs:384, closing.rs:258, address_wait.rs:124 have the same pattern (not T923's files).; split the task or fix the plan, then run `python3 -m runner --requeue T923 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T941: plan gap reported: PLAN GAP: outside ownership: kit/prompts/T941.md. The T941 edit rewrites tests/e2e/j3.ts:323 (`const mark = psql("SELECT clock_timestamp()");`), which kit/prompts/T941.md quotes word for word in its Source lines. So `gen_prompts.py --check` (part of scripts/prehandin.sh) reports `ERROR T941: stale, differs from the template output` once the task's own edit is in; it passes at origin/main. The task cannot regenerate its own protected prompt. Reviewer (opus, head 0ed3954811d789d81390d8a39840f157da4522e2) confirmed the cause. The j3.ts change itself is approved. Fix: plan task regenerates T941's ; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T941 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T941 (since 2026-12-01T09:03:17Z, no attempt used; a plan change fixes it): outside ownership: kit/prompts/T941.md. The T941 edit rewrites tests/e2e/j3.ts:323 (`const mark = psql("SELECT clock_timestamp()");`), which kit/prompts/T941.md quotes word for word in its Source lines. So `gen_prompts.py --check` (part of scripts/prehandin.sh) reports `ERROR T941: stale, differs from the template output` once the task's own edit is in; it passes at origin/main. The task cannot regenerate its own protected prompt. Reviewer (opus, head 0ed3954811d789d81390d8a39840f157da4522e2) confirmed the cause. The j3.ts change itself is approved. Fix: plan task regenerates T941's prompt, or the prompt stops quoting that line.; the last pre-hand-in gate before it: pre-hand-in gate red on df93ea3c91fa (bash scripts/prehandin.sh, D-1300):
- Strict plan check red: 8 problem(s) on tasks still to run (+371 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T862 | privacy: the email she types in her own conversation is kept | BLOCKED | 3 | 46 min | 11:39Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T923 | messaging and intake: CR-TEXT-RULES send-path and quiet-hour | BLOCKED | 2 | 59 min | 11:10Z | Budget stop after the fix round. Reviewer 1 finding (fixed in c833f0e74, not re-reviewed): app/intake/src/handlers.rs te |
| T912 | intake: the INT-038 age check reads every own-school and gra | QUEUED | 1 | 39 min | 10:24Z | Reviewer 2 on head 0388b99f3b32010b00b3deafbf63b7522e3e9132 ended FINDINGS: / 1. app/intake/src/age_school.rs:87: a clau |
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
| T888 | runner (harness): the runner runs E2e and Ally at hand-in wh | done | 1 | 69 min | 12:23Z |  |

### Plan and harness merges on main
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
- 15:52Z Plan: DRAFTS-12/13 wired, T915/T916/T917 added, T898 retry findings (D-6157 to D-6166) (#1599)
- 13:16Z Plan: two lanes (D-6144); DRAFTS-10 and DRAFTS-11 wired (D-6145, D-6146) (#1598)

## Progress (requirements verified)

**Requirements verified:** 433 of 736 (58.8%) · partial 294 · unstarted 9
**Tasks merged (throughput only):** 732 of 873

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 9 | 17 | 3 | 29 |
| businesses | 30 | 27 | 1 | 58 |
| calls | 9 | 16 | 0 | 25 |
| consent | 19 | 16 | 0 | 35 |
| fees | 19 | 33 | 0 | 52 |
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
- Pacing (session_reading 2026-12-01T11:12:10Z (week)): week: 130.2M used, 63.8M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-14T02:21:33Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 375 of 443 done
- stage 6: 0 of 78 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- T893 (lease until 2026-12-01T14:36:51Z)
- lane 2: T912 (lease until 2026-12-01T14:15:31Z)

## Last usage reading
- {"task": "T862", "at": "2026-12-01T11:39:39Z", "input_tokens": 162, "output_tokens": 43811, "cache_read_input_tokens": 3744610, "cache_creation_input_tokens": 181429}
