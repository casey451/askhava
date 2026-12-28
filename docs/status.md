# Where Laftly stands

Runtime notes dated December 27, 2026. Counts, town-pause wiring and the gaps marked "none yet" checked December 28. For an engineer who has never seen this project. This page says what works, what does not, and what nobody has tried. It is updated when one of those changes.

**In one paragraph.** Laftly is unfinished and has never been live. There are no customers, no vendor accounts and no server. The code runs on one computer against fake versions of every outside service (`make demo` shows it with fake people in it; see "See it running" in the [README](../README.md)). The main journeys work there from start to finish and are covered by automated tests. Some finished parts are not connected to anything yet, a few promises on the pages are ahead of the code, and nothing has met a real vendor.

## What works, with fake vendors

Each line is covered by automated tests on a real PostgreSQL database. The six areas marked † also run in a real browser, from the first step to the last (`tests/e2e/`).

- **Asking for quotes †.** A homeowner starts by text or web chat, proves their phone with a code, answers a few questions and sends the job. Contact details are taken out of the text before it is stored or any AI reads it.
- **Matching and quoting †.** Businesses that do the work, serve the town and hold a suitable license get a job card by email. Their quotes appear on the homeowner's private page in the order they arrive.
- **Picking and paying †.** The homeowner picks with a code. The business confirms and pays $25, $75 or $199 by card, or nothing where a rule makes the job free. Only then does it get the homeowner's first name and job address.
- **After the pick.** Masked calls, reminders, a backup pick when a business does not answer, a check-in, private feedback, disputes, and automatic refunds when a homeowner can't be reached or cancels before talking to the business. When texting is unavailable, the check-in can go by email if the homeowner provided a contact email and Laftly has a checked mailing address.
- **Business sign-up and portal †.** License check against the state list, identity code, terms, job types, billing and statements. The team page can change or remove a member, but nothing can add one, so today a team is the business's owner alone.
- **Owner portal †.** Two-step sign-in, passkeys, alerts, all/trade pause switches (town pause not wired), refunds, help requests, money, scorecard, audit log. The figures for how fast businesses respond stay empty, and delivered and bounced email counts stay at zero.
- **When things break †.** Laftly can retry a failed text by email. It checks for an earlier charge before trying a payment again. Safe mode pauses charges until the owner looks.
- **Texting rules.** Consent text first, opt-out words in English and Spanish, and quiet hours in both Arizona time and the phone's own time zone.
- **Safety replies.** A message about gas, smoke or fire, a carbon monoxide or smoke alarm, or an electrical danger gets safety advice before anything else. A message that says a person or pet is hurt or trapped gets a "call 911" reply, whatever the trade. It reads for known ways to say it, so it can miss an unusual one. Sudden illness, such as a heart attack, is not covered. While texting is paused, the owner gets an alert, and the person gets the message by email when one is on file; otherwise they go on the owner's call list. A 911 text sent more than 5 minutes late also alerts the owner.
- **Backup and restore.** An encrypted nightly export and a restore, proven by an automated test on one computer.
- **The site.** Public, legal and help pages. Automated accessibility checks open every page address at three widths.

## Built, with gaps in how the parts are reached or used

The parts below are built, but a step, connection or way to reach them is still missing. The last column names relevant build tasks in `kit/tasks.json`. "None yet" means no queued task was found for the remaining gap.

**Licenses, picks and payment**

| Feature | Where it is | Task |
|---|---|---|
| Auto-confirm: a business agrees in advance to pay if picked | `app/picks/src/auto_confirm.rs`, `app/payments/src/off_session.rs`, `set_auto_confirm` in `app/portals/src/business_actions.rs` | T689, T731; planned prerequisites T1027 to T1029 |
| Live license lookup at the moment of a pick | `check_at_pick` in `app/picks/src/confirm.rs` | T943, T575, T576 |
| Refusing a quote above what a license class allows | `check_project_limit` in `app/licensing/src/class_map.rs` | T687 |
| Storing a septic, alarm or home inspector license already checked with the agency (no agency lookup is connected) | `record_agency_license` in `app/licensing/src/holder.rs` | none yet (T374 and T653 done) |

**Businesses**

| Feature | Where it is | Task |
|---|---|---|
| Adding a team member, verifying their email on first sign-in, and notifying the owner when a member confirms (these steps are not connected) | `add_member` in `app/businesses/src/team.rs`, `verified_by_link` in `app/businesses/src/email_verification.rs`, `member_confirmed_line` in `app/picks/src/confirm_reminders.rs` | none yet (T220, T196 and T197 done) |
| A business answering by text: "YES 1042" or "CONFIRM 1042" with a link sent back, "HOLD 1042", "AWAY 3", or a question about its pick | `read_business_word`, `read_time_word` in `app/picks/src/confirm.rs`, `mint_text_confirm_link` in `app/portals/src/action_links.rs`, `live_pick_reply` in `app/picks/src/aftermath.rs` | T683, for YES and CONFIRM only |
| Hold, Away, Busy and Pause links in emails (the pages exist, no email carries the links) | `app/server/src/action_links.rs` | T577 |
| "Link this phone" and "Ask about a charge" pages can act from valid links, but the blocked-phone email and receipt do not carry them | `pending_link` in `app/calls/src/link_reply.rs`, `ask_charge` in `app/server/src/action_links.rs` | none yet (T455 and T458 done; planned T1064 stops opening masked lines) |
| The log of notices sent, and when each was opened and acted on (its page is always empty) | `record_notice`, `record_acted` in `app/messaging/src/email_timing.rs` | T678, for job card emails sent and opened only |
| Marking a business email address that bounces, and an extra hour to confirm when every pick email bounced | `receive_email_event` in `app/messaging/src/email/webhooks.rs`, `mark_returned` in `app/businesses/src/email_verification.rs`, `bounce_grace` in `app/picks/src/confirm.rs` | T659, not the extra hour |
| Stopping after-hours emergency cards to a business that ignores them, and its sign-up link to turn them on | `suspend_after_hours` in `app/businesses/src/emergency_switch.rs`, `held_back_link` in `app/portals/src/emergency_switch_page.rs` | T678, not the link |
| A business's own quiet times | `set_own_hours` in `app/businesses/src/service.rs` | T735 |
| Changing job types after sign-up (the page works at `/b/job-types`, but no page links to it) | `app/portals/src/job_types_page.rs` | none yet (T375 done) |
| Sending a business a notice that its sign-up is still under review (tracking due and sent notices is built) | `review_due`, `review_told` in `app/businesses/src/signup.rs` | none yet (T081 done) |
| Codes that show which flyer or partner sent someone (every link counts as "web") | `register_source_code` in `app/businesses/src/source_codes.rs` | T981, T569 |
| Mailed letters with an identity code (sign-up records the letter step, but no letter is sent) | `LobLetters` in `app/adapters/src/letters.rs` | T133, vendor adapter and test mode only |

**Homeowners**

| Feature | Where it is | Task |
|---|---|---|
| AI wording of questions and job cards (AI reading of the request is connected), and a written summary of a design job | `write_scoped` in `app/ai/src/writing.rs`, `with_design` in `app/quotes/src/job_page.rs` | T1004 |
| An AI example picture for a design job, AI checks of photos and of a quote's note, and telling a homeowner a photo was left off (ordinary photo intake and local note checks work; concept images are deferred until after launch) | `make_concept` in `app/privacy/src/media_fetch.rs`, `concept_step` in `app/intake/src/design.rs`, `card_photo` in `app/quotes/src/photos.rs`, `screen_note` in `app/quotes/src/notes.rs`, `left_off_note` in `app/intake/src/photos/wording.rs` | none yet |
| A custom phone call that reads out the homeowner's code (after the texting launch gate, the pick page already offers a tap-triggered Verify call when texting is unavailable, no conversation email exists, and the homeowner has not opted out) | `may_code_call`, `code_call_twiml` in `app/calls/src/voice.rs` | none yet (T863 done for the Verify call) |
| Text to the homeowner after their complaint is counted | `ReplyFacts` in `app/businesses/src/complaints.rs` | T713 |

**Running the service**

| Feature | Where it is | Task |
|---|---|---|
| Two owner tools: manually marking a push item done (closing a help request already clears it), and checking for Arizona towns in an owner editor (there is no editor for the service-wide towns list) | `mark_push_item_done` in `app/ops/src/alerts.rs`, `check_towns` in `app/intake/src/routing.rs` | none yet |

## Not built yet

- **Contact sharing (T1031 to T1044, T1063, T1064, T1066, T1068 to T1070).** Planned on December 27, 2026 (D-7705): the picked business will get the customer's phone number or an email, whichever the customer chooses, in place of the masked call line, and refunds will no longer depend on call records. None of it is built. Today every pick still opens a masked line and the phone number stays hidden, so the rules in `docs/spec/` are ahead of the code here.
- **Customer accounts, and a second sign-in step for businesses (T1045 to T1062, T1065, T1067).** Planned on December 27, 2026 (D-7706). A customer has no account today: each request opens by its own link, and the guest page at `/h` lists requests by phone number. The build spec is [accounts/README.md](accounts/README.md).
- **Real file storage (T134).** Backups, photos and the off-database audit copy go to a local folder. The live settings refuse a local folder, so **the live worker program can't start today**, and there is no off-site backup.
- **Incoming email (T133, T740, T742).** Nothing receives a reply, a help request or an opt-out sent by email. The owner's help reply goes out by text only.
- **Real license lists (T134).** The state and city lists are read from test files. No list or lookup is planned for the agencies that license septic pumpers, alarm installers and home inspectors.
- **A portal page for changing the towns a business serves (T735)**, and "Where did you hear about us" at sign-up (T569).
- **Spanish beyond the first pages.** The information pages, business sign-up and texts have Spanish. The request, quote and portal pages are English, apart from a few lines. The Spanish pages flag the pending native-speaker review and label the quote request buttons that open in English.
- **A Spanish business portal.** A business can sign up in Spanish, then gets an English portal. Open question: nothing written asks for one, and no task is planned.
- **Reporting a wrong pest control license.** A homeowner's report should pause that business's pest jobs. The pause is written (`app/licensing/src/pest_report.rs`), but no page or text leads to it. Open question: no task is planned, and pest control is marked open at launch in `docs/catalog/categories.yaml`.
- **AI quote summaries.** `quote_summary` always returns nothing. No task is planned.
- **A hosted test site (T135).** The [deploy guide](deploy.md) is written but has never been tried on a host, and it lists the settings a start needs, not every one. Until December 26, 2026 the production image could not be built: a base image lacked a library the passkey code needs. That is fixed. On one computer, its two build stages then ran, and the finished programs started on a test database with fake settings. The last stage, which adds system packages, could not be tried there. The `image` job on GitHub builds the whole image when the code, the `Dockerfile` or a package list changes. It is not a required check.

## Promises that are ahead of the code

The words below are on draft pages. Each must be made true, or changed, before a real person uses the service.

- **Live license check at each pick.** Licenses are checked against a list loaded daily, not live at the pick (T943).

## Known bugs

- Septic pumping, alarm systems and home inspection remain open for sign-up by owner choice. Laftly cannot yet check the agency licenses needed for these trades. No business gets those jobs until the checks work.
- The billing help form and text replies can show a charge to the business owner or a member with billing access. Incoming email replies still have no route to that answer.

## Behavior to know

- The pick page promises a text only when texting is available. Otherwise it directs the homeowner to the page for updates.
- Confirmed deletion now covers answers and properties. A hold can delay deletion. Laftly checks for a deletion before saving a delayed photo or conversation email (T947).

- Web chat records SEND immediately. The page waits about three seconds for a business count before falling back to an acknowledgment. A later count can appear on the next turn.
- For web-only picks, the private chat shows the caller and callback number on the next turn while the masked line is active. The number stays out of conversation history.
- If several jobs could match a no-quote reply, a single digit cannot select one. A homeowner can still close a specific request with CLOSE and its number.
- A business reviews a price-dependent fee before sending a quote. A change to the displayed fee or its basis requires another review. A firm price with no trip fee no longer implies an on-site estimate.
- A later request in the same trade can open a second job. At the two-hour mark, Laftly checks how many words match the earlier description. Fewer than half starts a new job, even if the homeowner meant the same problem (INT-009, INT-010).
- If a business enters a texting number already in use, the general error protects the other business’s privacy (D-7682).
- After a restore, replay checks Stripe charges and Twilio texts only. Email sent since the backup can go out again. Before starting either program, compare outstanding email and tasks that could recreate it with the provider’s records. Keep both programs stopped if any delivery is uncertain or already happened. See [runbook section 8, step 9](runbook.md).
- Recovery reserves job numbers visible in the carrier’s sent texts. Redacted messages or missing records can hide a number. Before resuming intake, check any gaps in the log. A text with an uncertain match stays on hold, even after a restart. Recovery cannot match business recipients. There is no owner screen or command to release held texts yet. See [restore step 12](runbook.md).
- A failed complaint task holds the affected homeowner’s records. If the task is damaged and its job cannot be identified safely, all contact deletions wait for review.

## Known risks

- **Tested only with fakes.** Twilio, Stripe, Resend, Lob, Claude, the license lists and file storage have never been called for real. The fakes in `stand_ins/` were written by the same AI that wrote the product.
- **Vendors may say no.** Twilio has not approved the texting campaign, and Stripe has not confirmed the fee model.
- **Rare payment cases.** If a pick ends while its confirmation page loads, Laftly now queues cancellation of an unpaid payment (T953). It does not check older payments for this problem. Cancellation, refund recovery and card inquiries still need Stripe test-mode verification.
- **Missed emergencies.** A report such as "400 smoke kitchen dr" now triggers the 911 warning. A smoke word in a numbered street name can still be mistaken for part of the address when the message gives no other sign of danger.
- **Unused web chat numbers.** The daily cleanup checks unused numbers 48 hours after entry or the latest successful verification. Active chats, recent use, pending work, holds and linked records can delay or prevent deletion. Previously verified numbers that lost their tracking record cannot be dated safely. The privacy policy still needs review.
- **One person.** The app allows one owner, and nobody covers for them. An owner whose only sign-in method is a passkey can't reset a forgotten password, so they need an authenticator app too.
- **Checks on `main`.** Each change is tested on its branch before merging. The nightly full run on `main` has been off since December 19.
- **Security.** A few security follow-ups are tracked privately with the owner. No outside person has tested its security. [The security overview](security-overview.md) says what is built and what isn't.

## Reviews still owed

- **A lawyer:** every legal page, the texting consent and the business terms. All are drafts written with AI research.
- **A native Spanish speaker:** every Spanish page and text, the safety texts first.
- **A person using a screen reader:** the script is in [a11y.md](a11y.md).
- **The state contractor board:** which license class covers garage doors.

## Engineering debt

- Many functions report a database failure without logging the cause.
- About 50 product source files are over the project's own limit of 800 lines. `scripts/check_file_size.py` lists them and stops them growing.
- Code comments carry build task and decision numbers that mean nothing to a newcomer.
- Test fakes and helpers are copied between files, and a few browser tests sometimes fail by chance.
- Build history sits beside the product. The [README](../README.md) says which folders to ignore.

## What it takes to finish

Latest recorded [runner status](https://github.com/casey451/askhava/blob/b809a9cc736ff5658d17c304f317d092d78eb5b9/STATUS.md) and task-state snapshot, December 28, 2026; task IDs checked against main `07664745`. The runner was idle in this snapshot. The owner-directed pause remains in force (D-7631); only the owner restarts the build.

- **901 of 1,051 build tasks are DONE; 150 are not.** Of those 150, 100 are queued, T511 is blocked on stage 6 proof, and 49 are in the plan but not yet in runner state. Owner gates are not counted. Task throughput is not product readiness.
- **The runner's recorded count is 430 of 763 requirements verified (56.4%), 302 partial and 31 unstarted.** It requires merged green tasks, merged ownership of every covering test entry and a later green nightly on main. Privacy (8 of 38), fees (18 of 54) and security (19 of 63) are furthest behind. This count is not proof that every feature is wired: see the runtime gaps below. Nothing has been tested against a real outside service, and the nightly-main workflow is manually disabled.
- **20 of the 24 plan tasks whose goal contains "Gate C blocker" are unfinished**, including T943 and T946. That text count includes the owner launch gate T145.
- **Test site.** The owner opens test accounts (T127). Connect vendors in test mode (T129 to T134), build contact sharing and accounts (T1031 to T1070), and test the main journeys and a restore on the hosted site (T135 to T139).
- **Simulated failures.** After the readiness review (T242), the owner decides whether to proceed (T243). Build the simulation tools and test payments (T234 and T235), then run three rounds of simulated failures (T237 to T239).
- **Launch.** Finish the final review (T140 to T142) and the owner's walk-through (T144), then go live (T145) and take the first real payment (T146).
- **Outside the code:** form the company, get the legal and Spanish reviews, buy licensed photos to replace the AI-made ones, and choose a host.

The cost of finishing is not recorded anywhere here.

These 12 requirements have known runtime gaps and every task naming them in the current graph is DONE. The December 25 version of this page listed eleven; CARD-016 was added here after checking its wiring on December 28. They are not an exhaustive list, nor a claim that all 12 are currently counted verified. Many "none yet" rows above still need the same check.

| Requirement | What is missing |
|---|---|
| INT-023 | A call-back alert for a homeowner who can't be texted at all and left no email, for example after opting out (`queue_call_back`). A text that fails three times with no email on file does raise one. |
| OPS-026 | A way for the owner to set the "away until" date (`set_away_until`). The HELP reply and the business portal would show it. |
| OPS-032 | The line in the owner's daily push that says Twilio restored a suspended number. Nothing raises that alert. |
| FEE-033 | The owner's flag for a business whose prices often sit just under a fee step (`tier_edge_flag`). |
| BIZ-026 | The "We see your updated record" message. The sign-up does restart when the license record changes. |
| BIZ-031 | The one email saying requests in a trade have started (`claim_launch_notice`). The sign-up page promises it. |
| BIZ-042 | The "Send a sample pick" step and its question "Did your phone alert you?", and noticing an emailed OK (`sample_pick_on_open`, `record_ok_reply`). |
| BIZ-044 | A switch in the portal to turn the monthly missed-jobs email off (`set_missed_cards_email`). |
| BIZ-048 | Sending the advertising email to businesses that asked, and the link that stops it (`recruiting_email`, `stop_recruiting`). |
| CALL-012 | A way for a business to unlink one phone (`unlink_phone`). Removing a team member does unlink theirs. |
| WEB-022 | The full "Who runs Laftly" section in English and Spanish on the help page. The page has a shorter note in English. |
| CARD-016 | The owner town pause: the matching rules support it, but the production pool reads all/trade switches only and supplies no towns (`app/quotes/src/card_pool.rs`, `owner_pauses`). T184 and T716 are DONE; no unfinished task names CARD-016. |
