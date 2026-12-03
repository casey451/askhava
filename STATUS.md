# Ask Hava build status

Updated 2026-12-03T06:20:28Z by runner 4a9ce9b82ef5 (actions).

**Idle since 06:20Z; 768 of 922 done; week 86% used, resets Thu 2026-12-03 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 768 of 922 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 06:20Z (no task in progress)
- **Week:** 86% used, 22.0M tokens left; resets Thu 2026-12-03 17:00Z (10:00 am Phoenix)
- **Last run:** 06:15Z, 4 min before this update
- **Keeper:** last ran 06:04Z, next wake 08:49Z

## Needs attention
- BLOCKED T222: plan gap reported: PLAN GAP: app/picks/src/handlers.rs:107-110 and app/picks/src/reminder_run.rs:189-191: the original pick email (template pick_notice, app/messaging/templates/en.json:352-356) and its first reminder carry no Confirm link, only "Can't take it". T222 M02/Q2 (kit/prompts/T222.md:11) makes a missing original-email Confirm link a hard PLAN GAP: add one narrow stage-5 predecessor adding a per-recipient signed Confirm link (ActionKind::Confirm) to the pick notice and reminder, with T222, T851, T853, T533 depending on it. Only Confirm link today is the open-cards digest (open_cards_run.rs:221, server l; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T222 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T851: plan gap reported: PLAN GAP: app/picks/src/handlers.rs:109 and app/messaging/templates/en.json:352 — the original pick email has no Confirm action link (pick_notice carries only {job, window, cant_take}; business_notices.rs:368/398-404 adds no /b/a/confirm link; mint_action_link Confirm is minted only in the open-cards digest, lib.rs:2008). T851 cannot drive "Confirm signed out from the email" without a minted token (D-6333 Q2). Reviewer confirmed; no task owns the fix. Needs a narrow stage-5 predecessor adding a member-specific Confirm link to pick_notice/pick_notice_emergency (both languages).; fix the plan (the task's kit/tasks.json entry or prompt, the decision in its `decisions` list), then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."` (D-2859)
- BLOCKED T924: review_missing on 3483af315b37 (D-3728): not proven reviewed or worker-made
(b) 1e33c3e38072 Merge main into claude/task/T924-vault-release-phone-and-grant-fixes (runner update merge, D-620): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) 46747774fa66 T924: phone_shaped reads the scrubber's normalized text, figure dash joins (D-6388): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) a1b38872ca52 Merge main into claude/task/T924-vault-release-phone-and-grant-fixes for the next attempt (D-583): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) d71765991e42 T924: phone_shaped joins on Unicode whitespace and dashes; comma residual logged (D-6387): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) 7608aaf7367e T924: phone_shaped flags 7+ digit groups, any 10-digit split and / _ joiners (D-6386): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) 8c65828f77ff Merge main into claude/task/T924-vault-release-phone-and-grant-fixes for the next attempt (D-583): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) d3b94b6662d4 T924: phone_shaped catches ddd-dddd anywhere, unit plus ZIP+4 kept (D-6385): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) d1ebef212447 T924: trim the intake guide under 5,500 bytes, details moved to NOTES (D-5080): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) a73f80f743ed T924: intake guard as a NOTES test line, guide stays under its cap (D-5080, D-6385): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) e99ecd2615be T924: keep the prompt's cited source lines in place (D-6385): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
(b) a4ef922a96d0 T924: CR-VAULT phone-in-address, release grant and request-ID fixes (D-6194, D-6385): no --worker-agent transcript holds Git's `[claude/task/T924-vault-release-phone-and-grant-fixes-a4 <abbrev>]` line for it
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- PLAN GAP T723 (since 2026-11-24T00:30:33Z, no attempt used; a plan change fixes it): T723: measures 48% of the context window, over its 45% limit
- Strict plan check red: 14 problem(s) on tasks still to run (+391 on DONE tasks); first: T704: stored context_pct 33% but it measures 37%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T749 | messaging: the unused `business_pick_waiting` text template  | QUEUED | 2 | 46 min | 06:20Z | runner smoke red on 4a9ce9b82ef5 (bash scripts/smoke.sh, D-3530): / running 13 tests / test td_pick_36_the_code_page_doe |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 4 | 4 min | 05:31Z | PLAN GAP: app/picks/src/handlers.rs:107-110 and app/picks/src/reminder_run.rs:189-191: the original pick email (template |
| T870 | server and portals: her data download includes the conversat | done | 1 | 64 min | 04:30Z |  |
| T964 | Harness: conditional post-intent Confirm fault | done | 1 | 54 min | 03:36Z |  |
| T963 | Site: suspension banner status role | done | 1 | 49 min | 03:30Z |  |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 1 | 3 min | 03:15Z | PLAN GAP: app/picks/src/handlers.rs:109 and app/messaging/templates/en.json:352 — the original pick email has no Confirm |
| T955 | E2e harness: shared positive-first journey evidence and fake | done | 3 | 37 min | 02:45Z | Reviewer 2 on head 1c8e9acc29ea773e3f7281fc0a4357ce7a1861eb: FINDINGS. tests/e2e/journey_proof.ts:76-81 phoneForms() cov |
| T957 | Licensing: preserve full state-record subclass names | done | 1 | 61 min | 02:09Z |  |
| T873 | intake: transport-neutral page variants of the timing, night | done | 2 | 69 min | 01:57Z | T873: built and committed (317763ae58 on 90a4fb4e70): migration 0219 warned_by, page variants in service.rs, consent gua |
| T955 | E2e harness: shared positive-first journey evidence and fake | QUEUED | 2 | 35 min | 01:41Z |  |
| T955 | E2e harness: shared positive-first journey evidence and fake | QUEUED | 1 | 1 min | 00:59Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | BLOCKED | 4 | 19 min | 00:57Z | Reviewer after the findings round (head d71765991e4223d24b055c7f97183e4f756eb347) still found: phone_shaped (app/privacy |
| T850 | e2e: clock-aware seed options in `keyed.ts` and `j2.ts`, old | done | 1 | 49 min | 23:48Z |  |
| T936 | portals: CR-PORTALS P02, a Confirm code is checked against a | done | 1 | 2 h 3 min | 23:43Z |  |
| T880 | harness: the vault-reader scan covers T862's two conversatio | done | 1 | 39 min | 23:38Z |  |
| T873 | intake: transport-neutral page variants of the timing, night | BLOCKED | 1 | 30 min | 22:49Z |  |
| T956 | Stand-ins (harness): fake Verify email and attempt evidence | done | 1 | 56 min | 21:54Z |  |
| T864 | intake: web dispatch after the code through ZIP, the replaye | done | 1 | 91 min | 21:27Z |  |
| T746 | server and portals: the business's Quote page and Confirm pa | done | 1 | 100 min | 20:24Z |  |
| T877 | privacy: the update address can come from the web chat (sour | done | 3 | 62 min | 20:17Z | review_missing on 21ab5add33ef (D-3728): not proven reviewed or worker-made / (b) 21ab5add33ef Move claude/task/T877-upd |
| T935 | intake and portals: CR-PORTALS P01, a photo yes/remove answe | done | 1 | 90 min | 19:00Z |  |
| T877 | privacy: the update address can come from the web chat (sour | QUEUED | 2 | 37 min | 18:48Z |  |
| T877 | privacy: the update address can come from the web chat (sour | check_failed | 1 | 67 min | 16:42Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | check_failed | 3 | 49 min | 16:19Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | QUEUED | 2 | 52 min | 14:59Z |  |
| T926 | privacy and ai: CR-VAULT scrub known-name, ScrubbedText Debu | done | 1 | 86 min | 14:49Z |  |
| T924 | intake, privacy and core: CR-VAULT phone-in-address, release | QUEUED | 1 | 46 min | 13:54Z |  |
| T862 | privacy: the email she types in her own conversation is kept | done | 5 | 59 min | 11:48Z | Reviewer 2 on head 11c9f7abb0d17247988d916ab49a94b147b5c50e: earlier two findings fixed; new findings: / 1. app/privacy/ |
| T933 | jobs and calls: CR-COMMS C08, a queued line close closes onl | done | 1 | 83 min | 10:09Z |  |
| T891 | server tests: the statement CSV stays on the real month afte | done | 3 | 54 min | 07:53Z | review_missing on 5f416f4431f2 (D-3728): not proven reviewed or worker-made / (b) fba118ad11c4 T891: D-6350 states the f |
| T932 | calls: CR-COMMS C02 and C03, a replayed or PIN-requested cal | done | 2 | 92 min | 06:56Z | PLAN GAP: outside ownership: app/core/src/db.rs, app/server/src/inbound_voice.rs / The parent-CallSid advisory lock (app |
| T891 | server tests: the statement CSV stays on the real month afte | QUEUED | 2 | 26 min | 06:45Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 727 · unstarted 9
**Tasks merged (throughput only):** 768 of 920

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
- Pacing (session_reading 2026-12-03T05:33:18Z (week)): week: 172.0M used, 22.0M left, resets 2026-12-03T17:00:00Z; projected finish 2026-12-18T04:13:32Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 411 of 458 done
- stage 6: 0 of 112 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T749", "at": "2026-12-03T06:20:27Z", "output_tokens": 10433, "cache_creation_input_tokens": 61840, "input_tokens": 57, "cache_read_input_tokens": 696109}
