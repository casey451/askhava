# Ask Hava build status

Updated 2026-12-06T11:59:53Z by runner 7632d368f891 (manual).

**Idle since 11:40Z; 802 of 935 done; week 19% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 802 of 935 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** idle since 11:40Z (no task in progress)
- **Week:** 19% used, 156.9M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 11:56Z, 3 min before this update
- **Keeper:** last ran 11:55Z, next wake 17:35Z

## Needs attention
- CLAIMS STOPPED: nightly success on ddef40e5b15c, failures_since_green 0; no stage passed its exit test
- BLOCKED T222: over budget: Worker hit budget stop. Committed 2253fb63c2: tests/e2e/j1_full.ts, j1_full.spec.ts, license fixture, D-5641. Steps 1-5 pass locally; step 5 template fixed to quote_update but not re-run. Steps 6-7, closing checks, D-6333 items, eslint, check_code_docs, prehandin and ally not done. Open for reviewer: picture-text signed with run token (departs from D-6165 wording); first reminder email Confirm link not checked.; split the task or fix the plan, then run `python3 -m runner --requeue T222 --plan-fix D-### --reason "..."` (D-6028)
- BLOCKED T801: Ally: failure
Ally failed at step: The accessibility suite (axe at 320, 768 and 1280 px, keyboard, reflow, spacing)
      79 |   expect(box.left, "words box left").toBeGreaterThanOrEqual(-0.5);
    > 80 |   expect(box.bottom, "words box bottom").toBeLessThanOrEqual(HEIGHT + 0.5);
         |                                          ^
      81 |   expect(box.right, "words box right").toBeLessThanOrEqual(width + 0.5);
      82 | }
      83 |
        at expectWordsInView (/home/runner/work/askhava/askhava/tests/a11y/request_first_screen.spec.ts:80:42)
        at /home/runner/work/askhava/askhava/tests/a11y/request_first_screen.spec.ts:123:3
    Error Context: test-results/a11y/request_first_screen-A11Y--dbe27--by-900-inside-the-viewport-main/error-context.md
  2 failed
    [main] › tests/a11y/request_first_screen.spec.ts:85:3 › A11Y-005: at 768 by 900 each /request control is wholly inside or wholly below the first screen 
    [main] › tests/a11y/request_first_screen.spec.ts:112:1 › A11Y-005 CON-025: with the safety-call consent shown, Tab reaches #chat-words at 1280 by 900 inside the viewport 
  1 did not run
  1610 passed (9.1m)
##[error]Process completed with exit code 1.
- BLOCKED T851: over budget: T851 stopped on budget. Committed 30fdcf985e adds tests/e2e/j2_full.ts and j2_full.spec.ts. Steps 1-2, capability step and the SMS request up to card sent pass locally. Still to do: clean-DB run of firmQuote (step 3) onward (bounce, $650 quote, pick, Confirm from pick email, charge, statement CSV, HOLD/Away/BUSY, closers); fix 10 eslint errors in j2_full.ts; add decisions entry D-6484; clear loopback IP hourly buckets per J1 precedent (D-5998); M06/M04 evidence. Recreate askhava_ci DB before re-running. prehandin not run.; split the task or fix the plan, then run `python3 -m runner --requeue T851 --plan-fix D-### --reason "..."` (D-6028)
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 16 problem(s) on tasks still to run (+407 on DONE tasks); first: T507: stored context_pct 32% but it measures 40%; regenerate

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 2 | 31 min | 11:40Z | T851 stopped on budget. Committed 30fdcf985e adds tests/e2e/j2_full.ts and j2_full.spec.ts. Steps 1-2, capability step a |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 5 | 27 min | 11:35Z | Worker hit budget stop. Committed 2253fb63c2: tests/e2e/j1_full.ts, j1_full.spec.ts, license fixture, D-5641. Steps 1-5  |
| T801 | site and server (harness): the chat page shows web dispatch' | check_failed | 4 | 68 min | 10:56Z | Runner smoke red on f50ffb10955b (reviewer-approved head): cargo test -p askhava-quotes --lib fails tests::update_texts: |
| T994 | messaging and server: every pick-notice email carries the re | done | 4 | 72 min | 10:11Z | PLAN GAP: outside ownership: tests/integration/tests/voice_calls.rs / Smoke red on 60edf62f41: td_call_06_no_route_lets_ |
| T566 | Tests (harness): voice_calls template slot list gains T994's | done | 1 | 28 min | 08:13Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 3 | 38 min | 08:12Z |  |
| T546 | intake: remove the unused `service::receive_chat` after the  | done | 2 | 94 min | 05:34Z | review_missing on 77d936790f55 (D-3728): not proven reviewed or worker-made / (b) b34851e79f99 T546 review: keep the acc |
| T547 | Stand-ins (harness): the fake Twilio accepts the fake busine | done | 1 | 45 min | 04:30Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 2 | 119 min | 04:30Z |  |
| T546 | intake: remove the unused `service::receive_chat` after the  | QUEUED | 1 | 27 min | 03:37Z |  |
| T994 | messaging and server: every pick-notice email carries the re | BLOCKED | 3 | 92 min | 02:55Z |  |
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

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 0 of 736 (0.0%) · partial 728 · unstarted 8
**Tasks merged (throughput only):** 802 of 935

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
- Pacing (session_reading 2026-12-06T10:57:52Z (week)): week: 37.1M used, 156.9M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-21T06:50:42Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 445 of 470 done
- stage 6: 0 of 113 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing

## Last usage reading
- {"task": "T851", "at": "2026-12-06T11:40:34Z", "output_tokens": 37486, "input_tokens": 228, "cache_creation_input_tokens": 157634, "cache_read_input_tokens": 13119150}
