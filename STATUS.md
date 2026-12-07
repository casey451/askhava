# Ask Hava build status

Updated 2026-12-07T03:17:06Z by runner cca13d9a3193 (actions).

**Building: T823 in progress since 03:05Z; 808 of 954 done; week 27% used, resets Thu 2026-12-10 17:00Z (10:00 am Phoenix).**

- **Tasks done:** 808 of 954 build tasks (owner gates not counted)
- **Stage:** stage 5; stage proofs recorded: 1, 2, 3, 4
- **Lane:** lane 2: T823 claimed 03:05Z, lease until 06:14Z; lane 3: T579 claimed 03:13Z, lease until 06:17Z
- **Week:** 27% used, 138.6M tokens left; resets Thu 2026-12-10 17:00Z (10:00 am Phoenix)
- **Last run:** 03:15Z, 1 min before this update
- **Keeper:** last ran 02:29Z, next wake 02:49Z

## Needs attention
- BLOCKED T863: Reviewer after findings round (head 5453afdffc61ec2cea1862d4e4e425ddc6584101) ended FINDINGS:
- app/portals/templates/pick_code.html:47: the code-field hint's else branch says "from our text" when view.channel is None. In email mode that happens after a failed or capped email send followed by Finish (NoCode).
- app/portals/src/pick_flow.rs:1594: latest_channel leaves view.channel = None when no attempt exists, so the email-mode page falls back to the text wording. Fix: keep the route's channel when there is no attempt, or make the fallback hint neutral; add a test for email send failed, then Finish.
Earlier finding (paused job saying text after Gate C) is fixed in 5453afdffc; smoke red on td_pick_46 fixed in 118673e3a8.; the last pre-hand-in gate before it: runner smoke red on f5e95bc87096 (bash scripts/smoke.sh, D-3530):
<p><a href="/es" lang="es" hreflang="es">Español</a></p>
<details class="menu" lang="en">
<summary>Menu</summary>
<ul class="menu-list">
<li><a href="/how-it-works">How it works</a></li>
<li><a href="/coverage">What we cover</a></li>
<li><a href="/business">For businesses</a></li>
<li><a href="/help">Help</a></li>
</ul>
</details>
</header>
<main id="main" tabindex="-1">

<h1>Finish your pick for request 1001</h1>
<p>You picked quote #1.</p>
<p id="pick-not-open" tabindex="-1" autofocus>We can&#39;t send your code here. You haven&#39;t picked a quote yet.</p>
<p><a href="/q/97f20e1aafee68333567223d33807f242e1535fe98726ab842a5c0e91e3cb3a1?#quote-1">Back to your quotes</a></p>

</main>
</body>
</html>
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    td_pick_46_a_paused_job_or_an_opted_out_number_gets_no_code

test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.97s

error: test failed, to rerun pass `-p askhava-security --test page_pick_privacy`
- PLAN GAP T119 (since 2026-12-07T03:05:05Z, no attempt used; a plan change fixes it): T119: dependency T630 is DONE but its owned file tests/integration/tests/web_chat_paused_emergency.rs is not on main
- PLAN GAP T365 (since 2026-11-12T04:23:07Z, no attempt used; a plan change fixes it): T365: not in kit/tasks.json
- Strict plan check red: 5 problem(s) on tasks still to run (+36 on DONE tasks); first: T511: measures 68% of the window, over its 65% limit; trim its reads or split it

## Last 24 hours
| Task | Title | Result | Attempt | Took | Ended | Retry reason |
|---|---|---|---|---|---|---|
| T630 | A web-chat emergency while the homeowner line is paused rais | done | 1 | 116 min | 02:25Z |  |
| T823 | intake: "How soon?", the emergency choice and the name-and-a | QUEUED | 1 | 57 min | 02:25Z | Second reviewer (head b67873e4a53fa69ce548370edc71f1e6211059d5) still FINDINGS: app/intake/src/rules.rs:252-264 (split_n |
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 4 | 117 min | 02:16Z | Budget stop after fix round. Head 68400b6afc fixes reviewer finding (route_off_text reads address before per-IP check; C |
| T901 | intake (harness): a web chat session that states an age unde | done | 4 | 66 min | 00:43Z | Reviewer 2 (head bb32c016bd34df15c92b303a7d1df1b13df3b843) FINDINGS: privacy, INT-038/PRIV-007. After a 13-17 stop on a  |
| T863 | portals and site: the pick code goes by email when texting i | BLOCKED | 3 | 59 min | 22:50Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 3 | 36 min | 22:50Z | PLAN GAP: app/server/src/inbound_text.rs:675 (paused_emergency is called only from the inbound-text path at :622, :998,  |
| T901 | intake (harness): a web chat session that states an age unde | BLOCKED | 3 | 42 min | 22:04Z |  |
| T863 | portals and site: the pick code goes by email when texting i | QUEUED | 2 | 102 min | 21:41Z |  |
| T567 | Confirm press records the FEE-015 authorization for a busine | done | 2 | 100 min | 21:23Z | PLAN GAP: outside ownership: tests/e2e/j3.ts / Reviewer-confirmed (head b46b46749d4f59ce95b210ddc8c2c339be112eb9): J3 st |
| T901 | intake (harness): a web chat session that states an age unde | QUEUED | 2 | 89 min | 21:08Z |  |
| T863 | portals and site: the pick code goes by email when texting i | QUEUED | 1 | 97 min | 19:46Z |  |
| T119 | Journey J4 (vendor outage), with closing checks | BLOCKED | 2 | 41 min | 17:23Z |  |
| T567 | Confirm press records the FEE-015 authorization for a busine | BLOCKED | 1 | 39 min | 17:14Z |  |
| T568 | A quote-page pick sends the homeowner the PICK-045 Done text | BLOCKED | 1 | 6 min | 16:06Z | PLAN GAP: outside ownership: app/messaging/templates/en.json, app/messaging/templates/es.json, app/messaging/src/update_ |
| T539 | site (harness): mount `POST /request/photos` behind its guar | done | 1 | 88 min | 15:50Z |  |
| T535 | intake (harness): the chat-only consent exemption goes (T801 | done | 1 | 72 min | 15:29Z |  |
| T901 | intake (harness): a web chat session that states an age unde | BLOCKED | 1 | 67 min | 15:21Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | done | 5 | 66 min | 13:27Z | Runner smoke red on f50ffb10955b (reviewer-approved head): cargo test -p askhava-quotes --lib fails tests::update_texts: |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 3 | 43 min | 13:13Z | PLAN GAP: app/payments/src/service.rs:343-379 (may_confirm refuses with NewAuthorizationNeeded; app/portals/src/confirm_ |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 6 | 26 min | 12:53Z | PLAN GAP: outside ownership: app/portals/src/confirm_pay.rs, app/payments/src/service.rs / No served path records a busi |
| T851 | Journey J2 full core: business sign-up through charge and st | BLOCKED | 2 | 31 min | 11:40Z |  |
| T222 | Journey J1 full core: homeowner text through day-3 DONE (SMS | BLOCKED | 5 | 27 min | 11:35Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | check_failed | 4 | 68 min | 10:56Z |  |
| T994 | messaging and server: every pick-notice email carries the re | done | 4 | 72 min | 10:11Z | PLAN GAP: outside ownership: tests/integration/tests/voice_calls.rs / Smoke red on 60edf62f41: td_call_06_no_route_lets_ |
| T566 | Tests (harness): voice_calls template slot list gains T994's | done | 1 | 28 min | 08:13Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 3 | 38 min | 08:12Z |  |
| T546 | intake: remove the unused `service::receive_chat` after the  | done | 2 | 94 min | 05:34Z | review_missing on 77d936790f55 (D-3728): not proven reviewed or worker-made / (b) b34851e79f99 T546 review: keep the acc |
| T547 | Stand-ins (harness): the fake Twilio accepts the fake busine | done | 1 | 45 min | 04:30Z |  |
| T801 | site and server (harness): the chat page shows web dispatch' | BLOCKED | 2 | 119 min | 04:30Z |  |
| T546 | intake: remove the unused `service::receive_chat` after the  | QUEUED | 1 | 27 min | 03:37Z |  |

### Plan and harness merges on main
- none

## Progress (requirements verified)

**Requirements verified:** 452 of 736 (61.4%) · partial 276 · unstarted 8
**Tasks merged (throughput only):** 808 of 954

| Area | Verified | Partial | Unstarted | Total |
|---|---|---|---|---|
| accessibility | 29 | 6 | 0 | 35 |
| ai | 11 | 15 | 3 | 29 |
| businesses | 35 | 22 | 1 | 58 |
| calls | 17 | 8 | 0 | 25 |
| consent | 27 | 8 | 0 | 35 |
| fees | 21 | 31 | 0 | 52 |
| intake | 18 | 26 | 0 | 44 |
| job-cards | 17 | 7 | 0 | 24 |
| licensing | 25 | 23 | 0 | 48 |
| lifecycle | 27 | 1 | 0 | 28 |
| messaging | 27 | 18 | 0 | 45 |
| ops-recovery | 29 | 24 | 1 | 54 |
| privacy | 9 | 22 | 0 | 31 |
| quiet-hours | 5 | 4 | 0 | 9 |
| quotes-pick | 28 | 28 | 0 | 56 |
| recurring | 10 | 1 | 0 | 11 |
| security | 24 | 28 | 3 | 55 |
| terms | 34 | 1 | 0 | 35 |
| website | 29 | 1 | 0 | 30 |
| wording | 30 | 2 | 0 | 32 |

A requirement is verified only when every task naming it merged green, every test entry covering it is owned by a merged task, and the nightly full run on main was green afterwards.

## Pacing
- Pacing (session_reading 2026-12-07T02:28:12Z (week)): week: 55.4M used, 138.6M left, resets 2026-12-10T17:00:00Z; projected finish 2026-12-22T10:42:26Z.

## Tasks done (throughput)
- stage 0.5: 0 of 1 done
- stage 1: 11 of 11 done
- stage 2: 80 of 80 done
- stage 3: 29 of 29 done
- stage 4: 237 of 238 done
- stage 5: 451 of 475 done
- stage 6: 0 of 128 done
- stage 7: 0 of 2 done
- stage checkpoint: 0 of 1 done
- stage kit: 14 of 15 done

## Running
- nothing
- lane 2: T823 (lease until 2026-12-07T06:14:42Z)
- lane 3: T579 (lease until 2026-12-07T06:17:06Z)

## Last usage reading
- {"task": "T823", "at": "2026-12-07T02:25:30Z", "cache_creation_input_tokens": 213812, "output_tokens": 43137, "input_tokens": 191, "cache_read_input_tokens": 4453141}
