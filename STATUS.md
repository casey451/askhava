# Ask Hava build status

Updated 2026-12-02T02:15:12Z by runner c0cbb5f27626 (actions).

**Idle since 02:12Z; 746 of 909 done; week 76% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 746 of 909 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 02:12Z (no task in progress)
- **Week:** 76% used, 45.4M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 02:14Z, 1 min before this update
- **Keeper:** last ran 02:02Z, next wake 04:39Z

## Needs attention
- BLOCKED T891: plan gap reported: PLAN GAP: outside ownership: tests/integration/tests/clock_composition_portal.rs. TD-SEC-10 (tests/integration/tests/architecture_migrations.rs:710) contradicts D-6305 (2) (docs/decisions.md:3206): the required direct test INSERT of a future-dated payments.ledger_entry row (and the portals.business_session insert) cannot live in app/server/tests/clock_composition_portal.rs, since under app/ no SQL may run outside query macros and a macro may not name another module's schema. Fix: T891 owns tests/integration/tests/clock_composition_portal.rs (function-form sqlx allowed, as deliverability_check.; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T891 --plan-fix D-### --reason "..."` (D-2859)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T746 (since 2026-12-01T22:04:30Z, no attempt used; a plan change fixes it): T746: measures 46% of the context window, over its 45% limit
- PLAN GAP T891 (since 2026-12-02T02:12:10Z, no attempt used; a plan change fixes it): outside ownership: tests/integration/tests/clock_composition_portal.rs. TD-SEC-10 (tests/integration/tests/architecture_migrations.rs:710) contradicts D-6305 (2) (docs/decisions.md:3206): the required direct test INSERT of a future-dated payments.ledger_entry row (and the portals.business_session insert) cannot live in app/server/tests/clock_composition_portal.rs, since under app/ no SQL may run outside query macros and a macro may not name another module's schema. Fix: T891 owns tests/integration/tests/clock_composition_portal.rs (function-form sqlx allowed, as deliverability_check.rs:64), plus a logged D-2853 in-place app/server/src/lib.rs exception (#[path], as session_sweep.rs:27 and purge_sweeps.rs:28) because D-736 forbids a test-layer dependency on askhava-server. Reviewer confirmed: PLAN-GAP: CONFIRMED. Worker c0cbb5f276 test passes 3/3 on its own; smoke red only on td_sec_10.; the last pre-hand-in gate before it: runner smoke red on c0cbb5f27626 (bash scripts/smoke.sh, D-3530):
- PLAN GAP T931 (since 2026-12-02T01:15:04Z, no attempt used; a plan change fixes it): T931: dependency T925 is DONE but its owned file tests/integration/tests/vault_release_races.rs is not on main
- PLAN GAP T932 (since 2026-12-02T01:15:04Z, no attempt used; a plan change fixes it): T932: dependency T925 is DONE but its owned file tests/integration/tests/vault_release_races.rs is not on main
- Strict plan check red: 10 problem(s) on tasks still to run (+374 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T891 | server tests: the statement CSV stays on the real month afte | BLOCKED | 1 | 57 min | 02:12Z | PLAN GAP: outside ownership: tests/integration/tests/clock_composition_portal.rs. TD-SEC-10 (tests/integration/tests/arc |
| T930 | server and businesses: CR-COMMS C05 and C07, queued notices  | MERGE_PENDING | 1 | 83 min | 01:57Z |  |
| T925 | picks, payments and calls: CR-VAULT release, re-view and mas | done | 1 | 115 min | 00:12Z |  |
| T954 | ci (harness): Coverage gets a 60-minute limit with phase tim | done | 1 | 41 min | 23:11Z |  |
| T734 | server and adapters: a business can leave in the portal, wit | done | 4 | 62 min | 23:06Z | merging main into the reviewed head conflicts in app/server/src/main.rs; a resync merges it in on this attempt (D-891) |
| T954 | ci (harness): Coverage gets a 60-minute limit with phase tim | resync | 1 | 41 min | 22:15Z |  |
| T734 | server and adapters: a business can leave in the portal, wit | resync | 4 | 2 h 11 min | 22:01Z |  |
| T657 | quotes and portals: quote-form and sign-in errors mark the f | done | 4 | 100 min | 20:48Z | Worker stopped with no edits: start smoke exceeded ~20 min. Finding: J3 step 5 owner sign-in (signInOwner, tests/e2e/own |
| T849 | server: the e2e web binary serves J1/J2 business time from t | done | 9 | 77 min | 20:23Z | PLAN GAP: tests/e2e/j3.ts:323-325 (owned by T118, T841, T847, T890; not T849) takes `mark` from the database's real time |
| T916 | Server: validate and persist optional Google/Yelp review lin | done | 1 | 94 min | 18:53Z |  |
| T920 | e2e harness: a fake business sending number for the keyed we | done | 1 | 59 min | 18:22Z |  |
| T824 | intake: "Close which?" expires 24 hours after it was asked | done | 1 | 73 min | 17:47Z |  |
| T902 | runner (harness): the gate skips the auto-merge wait when th | done | 1 | 46 min | 16:30Z |  |
| T862 | privacy: the email she types in her own conversation is kept | check_failed | 4 | 58 min | 16:14Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T849 | server: the e2e web binary serves J1/J2 business time from t | BLOCKED | 8 | 46 min | 15:27Z |  |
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

### Plan and harness merges on main
- 01:54Z Plan: TESTS-23 sentinel drafts as acceptance pointers on T966 to T969 (D-6355) (#1684)
- 01:43Z Plan: PLAN-8N, PF-NEXT8N fixes (D-6343) (#1679)
- 01:35Z Plan: PLAN-WEBCHAT-FINAL, web-chat and owner Gate C blockers (D-6342) (#1683)
- 01:24Z Plan: PLAN-D21-FINAL, cleanup before audits and sentinel split (D-6334) (#1678)
- 22:01Z Plan: DRAFTS-20 pointers (D-6326) (#1667)
- 20:03Z Plan: PF-NEXT8L, T863 widened, migrations renumbered, DRAFTS-19 (D-6325) (#1665)
- 19:55Z Plan: T862 a5 (D-6322); Gate C tasks, CI speed, DRAFTS-18 (D-6323); four lanes (D-6324) (#1663)
- 17:45Z Plan: T849 a9 (D-6303); TESTS-CALLS and review rulings (D-6304); PF-NEXT8J (D-6305); PF-NEXT8K (D-6311) (#1656)
- 12:54Z Plan: PF-NEXT8I fixes, T862 allowlist, T923 finish plan, STEPUP closed (D-6292 to D-6297) (#1649)
- 11:44Z Plan: T941 cites the J3 test, not the line it rewrites (D-6286) (#1646)
- 08:55Z Plan: T919 re-planned after attempt 4's review (boundary pins); T912 runs first (D-6275) (#1641)
- 05:58Z Plan: T941 counts J3's STOP by delta; T849 waits for it (D-6254) (#1636)
- 05:49Z Plan: T940 turns the Spanish switch on in three pick tests; T923 waits for it (D-6253) (#1635)
- 05:16Z Plan: T919 narrowed, T934, T925 V05, PF-NEXT8G/H, CR-PORTALS T935-T939 (D-6237 to D-6240, D-6246) (#1630)
- 03:11Z Plan: three lanes (D-6193; Casey: Yes) (#1610)
- 02:58Z Plan: TESTS-18/19 drafts wired into T927, T929, T930, T931, T932 (D-6226) (#1628)
- 02:41Z Plan: CR-MONEY/CR-COMMS fix tasks T927-T933 (D-6225) (#1626)

## Progress (requirements verified)

**Requirements verified:** 394 of 736 (53.5%) · partial 333 · unstarted 9
**Tasks merged (throughput only):** 746 of 896

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 28 | 7 | 0 | 35 |
| ai | 9 | 17 | 3 | 29 |
| businesses | 30 | 27 | 1 | 58 |
| calls | 9 | 16 | 0 | 25 |
| consent | 19 | 16 | 0 | 35 |
| fees | 17 | 35 | 0 | 52 |
| intake | 11 | 32 | 1 | 44 |
| job-cards | 15 | 9 | 0 | 24 |
| licensing | 23 | 25 | 0 | 48 |
| lifecycle | 22 | 6 | 0 | 28 |
| messaging | 24 | 21 | 0 | 45 |
| ops-recovery | 30 | 23 | 1 | 54 |
| privacy | 4 | 27 | 0 | 31 |
| quiet-hours | 4 | 5 | 0 | 9 |
| quotes-pick | 26 | 30 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 19 | 33 | 3 | 55 |
| terms | 35 | 0 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-02T01:05:44Z (week)): week: 148.6M used, 45.4M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-15T20:44:24Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 389 of 455 done
- stage 6: 0 of 102 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T891", "at": "2026-12-02T02:12:10Z", "output_tokens": 50904, "input_tokens": 218, "cache_read_input_tokens": 5190639, "cache_creation_input_tokens": 214183}
