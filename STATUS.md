# Ask Hava build status

Updated 2026-12-02T17:22:56Z by runner 5abe2989eed0 (actions).

**Idle since 16:42Z; 754 of 920 done; week 80% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 754 of 920 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 16:42Z (no task in progress)
- **Week:** 80% used, 35.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 17:10Z, 12 min before this update
- **Keeper:** last ran 16:53Z, next wake 17:13Z

## Needs attention
- BLOCKED T924: Ci: failure; Checks: failure
Checks failed at step: Rust dependency audit (cargo-audit, cargo-deny)
          ├── tracing-subscriber v0.3.23
          │   ├── askhava-core v0.1.0 (*)
          │   ├── (dev) askhava-jobs v0.1.0 (*)
          │   ├── (dev) askhava-quotes v0.1.0 (*)
          │   ├── (dev) askhava-security v0.1.0 (*)
          │   └── sentry-tracing v0.49.5
          │       └── sentry v0.49.3 (*)
          ├── webauthn-attestation-ca v0.5.5
          │   └── webauthn-rs-core v0.5.5
          │       └── webauthn-rs v0.5.5
          │           └── askhava-portals v0.1.0 (*)
          ├── webauthn-rs v0.5.5 (*)
          └── webauthn-rs-core v0.5.5 (*)
advisories FAILED, bans ok, licenses ok, sources ok
##[error]Process completed with exit code 1.
Ci failed at step: All five jobs passed
Checks: failure, Lint and slow tests: success, Python: success, Coverage: success, E2e: success
##[error]Process completed with exit code 1.
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- PLAN GAP T935 (since 2026-12-02T15:30:27Z, no attempt used; a plan change fixes it): T935: dependency T926 is DONE but its owned file tests/integration/tests/vault_scrub_photo_review.rs is not on main
- Strict plan check red: 8 problem(s) on tasks still to run (+380 on DONE tasks); first: T507: stored context_pct 32% but it measures 39%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T877 | privacy: the update address can come from the web chat (sour | check_failed | 1 | 67 min | 16:42Z | Ci: failure; Checks: failure / Checks failed at step: Rust dependency audit (cargo-audit, cargo-deny) / ├── tracing-subs |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | check_failed | 3 | 49 min | 16:19Z | Reviewer after the findings round (head d71765991e4223d24b055c7f97183e4f756eb347) still found: phone_shaped (app/privacy |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | QUEUED | 2 | 52 min | 14:59Z |  |
| T926 | privacy and ai: CR-VAULT scrub known-name, ScrubbedText Debu | done | 1 | 86 min | 14:49Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | QUEUED | 1 | 46 min | 13:54Z |  |
| T862 | privacy: the email she types in her own conversation is kept | done | 5 | 59 min | 11:48Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T933 | jobs and calls: CR-COMMS C08, a queued line close closes onl | done | 1 | 83 min | 10:09Z |  |
| T891 | server tests: the statement CSV stays on the real month afte | done | 3 | 54 min | 07:53Z | review_missing on 5f416f4431f2 (D-3728): not proven reviewed or worker-made / (b) fba118ad11c4 T891: D-6350 states the f |
| T932 | calls: CR-COMMS C02 and C03, a replayed or PIN-requested cal | done | 2 | 92 min | 06:56Z | PLAN GAP: outside ownership: app/core/src/db.rs, app/server/src/inbound_voice.rs / The parent-CallSid advisory lock (app |
| T891 | server tests: the statement CSV stays on the real month afte | QUEUED | 2 | 26 min | 06:45Z |  |
| T990 | site: V6 polish from UI-REVIEW (skip link, header, footer, r | done | 1 | 84 min | 05:33Z |  |
| T931 | businesses and portals: CR-COMMS C06, a business that left g | done | 1 | 100 min | 04:30Z |  |
| T932 | calls: CR-COMMS C02 and C03, a replayed or PIN-requested cal | BLOCKED | 1 | 56 min | 03:56Z |  |
| T891 | server tests: the statement CSV stays on the real month afte | BLOCKED | 1 | 57 min | 02:12Z |  |
| T930 | server and businesses: CR-COMMS C05 and C07, queued notices  | done | 1 | 83 min | 01:57Z |  |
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

### Plan and harness merges on main
- 04:27Z Plan: IMPL-D parts 2-3 pointers (D-6376); T932 close-on-drop lock guard (D-6377) (#1691)
- 03:51Z Plan: IMPL-D part 1 drafts on T933, T936, T964; T746 draft fixes (D-6370) (#1689)
- 03:42Z Plan: V6 polish from UI-REVIEW as claim-first task T990 (D-6369) (#1688)
- 03:05Z Plan: IMPL-A/B/C pointers (D-6356, D-6363); T891 test moves to tests/integration (D-6357) (#1687)
- 01:54Z Plan: TESTS-23 sentinel drafts as acceptance pointers on T966 to T969 (D-6355) (#1684)
- 01:43Z Plan: PLAN-8N, PF-NEXT8N fixes (D-6343) (#1679)
- 01:35Z Plan: PLAN-WEBCHAT-FINAL, web-chat and owner Gate C blockers (D-6342) (#1683)
- 01:24Z Plan: PLAN-D21-FINAL, cleanup before audits and sentinel split (D-6334) (#1678)
- 22:01Z Plan: DRAFTS-20 pointers (D-6326) (#1667)
- 20:03Z Plan: PF-NEXT8L, T863 widened, migrations renumbered, DRAFTS-19 (D-6325) (#1665)
- 19:55Z Plan: T862 a5 (D-6322); Gate C tasks, CI speed, DRAFTS-18 (D-6323); four lanes (D-6324) (#1663)
- 17:45Z Plan: T849 a9 (D-6303); TESTS-CALLS and review rulings (D-6304); PF-NEXT8J (D-6305); PF-NEXT8K (D-6311) (#1656)

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 727 · unstarted 9
**Tasks merged (throughput only):** 754 of 920

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 0 | 35 |
| ai | 0 | 26 | 3 | 29 |
| businesses | 0 | 57 | 1 | 58 |
| calls | 0 | 25 | 0 | 25 |
| consent | 0 | 35 | 0 | 35 |
| fees | 0 | 52 | 0 | 52 |
| intake | 0 | 43 | 1 | 44 |
| job-cards | 0 | 24 | 0 | 24 |
| licensing | 0 | 48 | 0 | 48 |
| lifecycle | 0 | 28 | 0 | 28 |
| messaging | 0 | 45 | 0 | 45 |
| ops-recovery | 0 | 53 | 1 | 54 |
| privacy | 0 | 31 | 0 | 31 |
| quiet-hours | 0 | 9 | 0 | 9 |
| quotes-pick | 0 | 56 | 0 | 56 |
| recurring | 0 | 11 | 0 | 11 |
| security | 0 | 52 | 3 | 55 |
| terms | 0 | 35 | 0 | 35 |
| website | 0 | 30 | 0 | 30 |
| wording | 0 | 32 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-02T15:00:28Z (week)): week: 159.0M used, 35.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-17T16:32:38Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 397 of 456 done
- stage 6: 0 of 112 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T877", "at": "2026-12-02T16:42:19Z", "cache_read_input_tokens": 1382216, "output_tokens": 16757, "cache_creation_input_tokens": 93036, "input_tokens": 63}
