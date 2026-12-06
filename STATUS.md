# Ask Hava build status

Updated 2026-12-06T08:48:55Z by runner 0b40620a0a12 (manual).

**Idle since 08:13Z; 800 of 935 done; week 18% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 800 of 935 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 08:13Z (no task in progress)
- **Week:** 18% used, 156.8M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 08:29Z, 18 min before this update
- **Keeper:** last ran 08:29Z, next wake 08:49Z

## Needs attention
- CLAIMS STOPPED: nightly success on ddef40e5b15c, failures_since_green 0; no stage passed its exit test
- BLOCKED T801: review_missing on befd556d0aa9 (D-3728): not proven reviewed or worker-made
(b) f080f804deab T801 fix round: existing-text line through web_existing_text_request (EN/ES), TD-INT-43 not-asked-again check (D-5768): no --worker-agent transcript holds Git's `[claude/task/T801-chat-code-not-optin <abbrev>]` line for it
(b) 89fda536cfb2 T801: regenerate T646's prompt for the moved chat.rs source line: no --worker-agent transcript holds Git's `[claude/task/T801-chat-code-not-optin <abbrev>]` line for it
(b) 5dc45e20037f T801: chat page shows web dispatch's replies with zero texts (D-5767): no --worker-agent transcript holds Git's `[claude/task/T801-chat-code-not-optin <abbrev>]` line for it
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 16 problem(s) on tasks still to run (+406 on DONE tasks); first: T507: stored context_pct 32% but it measures 40%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T566 | Tests (harness): voice_calls template slot list gains T994's | MERGE_PENDING | 1 | 28 min | 08:13Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 3 | 38 min | 08:12Z | Runner smoke red on f50ffb10955b (reviewer-approved head): cargo test -p askhava-quotes --lib fails tests::update_texts: |
| T546 | intake: remove the unused `service::receive_chat` after the  | done | 2 | 94 min | 05:34Z | review_missing on 77d936790f55 (D-3728): not proven reviewed or worker-made / (b) b34851e79f99 T546 review: keep the acc |
| T547 | Stand-ins (harness): the fake Twilio accepts the fake busine | done | 1 | 45 min | 04:30Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 2 | 119 min | 04:30Z |  |
| T546 | intake: remove the unused `service::receive_chat` after the  | QUEUED | 1 | 27 min | 03:37Z |  |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 3 | 92 min | 02:55Z | PLAN GAP: outside ownership: tests/integration/tests/voice_calls.rs / Smoke red on 60edf62f41: td_call_06_no_route_lets_ |
| T876 | intake and messaging: a web-only homeowner with an email get | done | 2 | 57 min | 01:29Z | Ci: failure; E2e: failure / E2e failed at step: The journeys (npx playwright test tests/e2e) / {"timestamp":"2026-12-05T |
| T545 | intake (harness): the chat-run web request runs on web dispa | done | 2 | 110 min | 01:19Z | Worker hit budget stop with 3 local commits (8f81d3dc5c, 96d1d8b79d, 69888c4ec4). Open PLAN GAPs: (1) tests/integration/ |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 2 | 58 min | 00:37Z |  |
| T876 | intake and messaging: a web-only homeowner with an email get | check_failed | 1 | 59 min | 23:30Z |  |
| T545 | intake (harness): the chat-run web request runs on web dispa | BLOCKED | 1 | 47 min | 22:08Z |  |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 1 | 21 min | 21:44Z |  |
| T760 | intake: an ALSO job opened before the ZIP gets its coverage  | done | 1 | 66 min | 21:41Z |  |
| T878 | intake: the web chat asks once how to send quote updates (Em | done | 2 | 59 min | 20:30Z | Budget stop after the fix round. Head 95ec4ded65 adds tests for the branches review 1 found untested (Text/Both while li |
| T736 | intake: a later text in an open request joins her job or ope | done | 1 | 116 min | 19:55Z |  |
| T878 | intake: the web chat asks once how to send quote updates (Em | BLOCKED | 1 | 37 min | 18:32Z |  |
| T892 | intake: the web update choice's storage: step 11a's once-per | done | 1 | 60 min | 16:44Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | done | 2 | 3 h 7 min | 12:32Z | Reviewer after findings round (head e96695c14864e1b8304307467154940ee91a17ba): FINDINGS. Privacy, INT-038: app/site/src/ |
| T719 | intake: a request with no job yet gets INT-019's no-reply wa | done | 1 | 115 min | 10:19Z |  |
| T866 | intake and site (harness): with texting live the web chat sh | QUEUED | 1 | 46 min | 09:12Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 728 · unstarted 8
**Tasks merged (throughput only):** 800 of 935

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 0 | 35 | 0 | 35 |
| ai | 0 | 26 | 3 | 29 |
| businesses | 0 | 57 | 1 | 58 |
| calls | 0 | 25 | 0 | 25 |
| consent | 0 | 35 | 0 | 35 |
| fees | 0 | 52 | 0 | 52 |
| intake | 0 | 44 | 0 | 44 |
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
- Pacing (session_reading 2026-12-06T06:43:13Z (week)): week: 37.2M used, 156.8M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-21T03:43:54Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 443 of 470 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T566", "at": "2026-12-06T08:13:26Z", "output_tokens": 4135, "cache_read_input_tokens": 237757, "cache_creation_input_tokens": 43604, "input_tokens": 24}
