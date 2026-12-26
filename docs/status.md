# Where Laftly stands

December 25, 2026. For an engineer who has never seen this project. This page says what works, what does not, and what nobody has tried. It is updated when one of those changes.

**In one paragraph.** Laftly is unfinished and has never been live. There are no customers, no vendor accounts and no server. The code runs on one computer against fake versions of every outside service (see "Try it" in the [README](../README.md)). The main journeys work there from start to finish and are covered by automated tests. Some finished parts are not connected to anything yet, a few promises on the pages are ahead of the code, and nothing has met a real vendor.

## What works, with fake vendors

Each line is covered by automated tests on a real PostgreSQL database. The four journeys marked † also run in a real browser, from the first step to the last (`tests/e2e/`).

- **Asking for quotes †.** A homeowner starts by text or web chat, proves their phone with a code, answers a few questions and sends the job. Contact details are taken out of the text before it is stored or any AI reads it.
- **Matching and quoting †.** Businesses that do the work, serve the town and hold a suitable license get a job card by email. Their quotes appear on the homeowner's private page in the order they arrive.
- **Picking and paying †.** The homeowner picks with a code. The business confirms and pays $25, $75 or $199 by card, or nothing where a rule makes the job free. Only then does it get the homeowner's first name and job address.
- **After the pick.** Masked calls, reminders, a backup pick when a business does not answer, a check-in, private feedback, disputes, and automatic refunds when a homeowner can't be reached.
- **Business sign-up and portal †.** License check against the state list, identity code, terms, job types, team, billing and statements.
- **Owner portal †.** Two-step sign-in, passkeys, alerts, pause switches, refunds, help requests, money, scorecard, audit log.
- **When things break †.** A text that keeps failing goes by email instead, a Stripe outage never charges a business twice, and safe mode pauses charges until the owner looks.
- **Texting rules.** Consent text first, opt-out words in English and Spanish, and quiet hours in both Arizona time and the phone's own time zone.
- **Safety replies.** A message about gas, smoke or fire, a carbon monoxide or smoke alarm, or an electrical danger gets safety advice before anything else. A message that says a person or pet is hurt or trapped gets a "call 911" reply, whatever the trade. It reads for known ways to say it, so it can miss an unusual one. Sudden illness, such as a heart attack, is not covered.
- **Backup and restore.** An encrypted nightly export and a restore, proven by an automated test on one computer.
- **The site.** Public, legal and help pages. Automated accessibility checks open every page address at three widths.

## Built and tested, but not connected yet

Nothing in the running product calls these. The last column is the queued build task in `kit/tasks.json`.

| Feature | Where it is | Task |
|---|---|---|
| Auto-confirm: a business agrees in advance to pay if picked | `app/picks/src/auto_confirm.rs`, `app/payments/src/off_session.rs`, `set_auto_confirm` in `app/portals/src/business_actions.rs` | T689, T731, T1027 to T1029 |
| Live license lookup at the moment of a pick | `check_at_pick` in `app/picks/src/confirm.rs` | T943, T575, T576 |
| Refund when a homeowner cancels after the business paid | `decide_cancel` in `app/payments/src/refund_rules.rs` | T680 |
| Refusing a quote above what a license class allows | `check_project_limit` in `app/licensing/src/class_map.rs` | T687 |
| Stopping after-hours emergency cards to a business that ignores them | `suspend_after_hours` in `app/businesses/src/emergency_switch.rs` | T678 |
| A business answering by text, "YES 1042" or "CONFIRM 1042" | `read_business_word` in `app/picks/src/confirm.rs` | T683 |
| Hold, Away, Busy and Pause links in business emails (the pages exist, no email carries the links) | `app/server/src/action_links.rs` | T577 |
| Text to the homeowner after their complaint is counted | `ReplyFacts` in `app/businesses/src/complaints.rs` | T713 |
| A business's own quiet times | `set_own_hours` in `app/businesses/src/service.rs` | T735 |
| Marking a business email address that bounces | `receive_email_event` in `app/messaging/src/email/webhooks.rs`, `mark_returned` in `app/businesses/src/email_verification.rs` | T659 |
| AI wording of questions and job cards (AI reading of the request is connected) | `write_scoped` in `app/ai/src/writing.rs` | T1004 |
| Mailed letters with an identity code | `LobLetters` in `app/adapters/src/letters.rs` | T133 |

## Not built yet

- **Real file storage (T134).** Backups, photos and the off-database audit copy go to a local folder. The live settings refuse a local folder, so **the live worker program can't start today**, and there is no off-site backup.
- **Incoming email (T133, T740, T742).** Nothing receives a reply, a help request or an opt-out sent by email. The owner's help reply goes out by text only.
- **Real license lists (T134).** The state and city lists are read from test files.
- **A portal page for changing the towns a business serves (T735)**, and "Where did you hear about us" at sign-up (T569).
- **Spanish beyond the first pages.** The information pages, business sign-up and texts have Spanish. The request, quote and portal pages are English, apart from a few lines.
- **A Spanish business portal.** A business can sign up in Spanish, then gets an English portal. Open question: nothing written asks for one, and no task is planned.
- **Reporting a wrong pest control license.** A homeowner's report should pause that business's pest jobs. The pause is written (`app/licensing/src/pest_report.rs`), but no page or text leads to it. Open question: no task is planned, and pest control is marked open at launch in `docs/catalog/categories.yaml`.
- **AI quote summaries.** `quote_summary` always returns nothing. No task is planned.
- **A deploy guide, a settings list and a hosted test site (T135).** Nobody has recorded building the production image.

## Promises that are ahead of the code

The words below are on draft pages. Each must be made true, or changed, before a real person uses the service.

- **Refund on cancel.** The business terms promise an automatic refund when the homeowner cancels before talking to the business. The rule is written but not connected (T680). The owner can refund by hand.
- **"Delete my data."** It removes contact details, photos, job text and feedback. It leaves the homeowner's answers and property records until the normal timed clean-up (T945 to T948).
- **Live license check at each pick.** Licenses are checked against a list loaded daily, not live at the pick (T943).
- **Away notice.** The home and business pages say they show when the owner is away. There is no such notice, and no task for it.
- **Accessibility statement.** It says pages working with screen readers is checked automatically. No test uses a screen reader.

## Known bugs

- The Confirm page says the price "gets set on site" even when the quote was a firm price. The fee charged is right; the reason shown is wrong.
- "Read the business terms" on the sign-up and "Why was I charged" pages leads to a missing page (`/terms/business`). The terms are at `/terms#business-terms`.
- The web chat prints "Laftly: Laftly:" before each reply, and its answer box keeps the label of the first question.
- On a job's page in the business portal, "Send a quote" and "Change your quote" lead back to the same page. The quote form opens only from the link in the job card email.
- The business's page for a paid job always says "No calls yet", even after calls. The call records themselves are kept.
- On an emergency job, the texts about the homeowner's pick wait until 8 a.m. if they are written at night. They should go at once (T402).
- A homeowner who used only the web chat gets no message saying which business will call and from what number. That message has no email version.
- If the first job in a request is one Laftly can't take, the whole request closes, and the homeowner hears nothing about the other jobs in it.
- "Never mind", sent before a request has any job, gets no answer to it.
- A business that signs up with a texting phone another business already uses sees a general error page, not the reason.
- Turning Spanish texts off does not stop two of the texts on a request already open in Spanish: the count of businesses it went to, and a refusal at the job card step.
- `make check` fails 12 tests on an untouched copy, because its local database role needs superuser rights that GitHub's has. It is not a product fault.

## Known risks

- **Tested only with fakes.** Twilio, Stripe, Resend, Lob, Claude, the license lists and file storage have never been called for real. The fakes in `stand_ins/` were written by the same AI that wrote the product.
- **Vendors may say no.** Twilio has not approved the texting campaign, and Stripe has not confirmed the fee model.
- **Rare payment cases.** Queued and not fixed: a refund retried after Stripe has forgotten it (T380), a card inquiry counted as a chargeback (T381), a late payment on a refunded pick (T795), a partial refund made in Stripe's own dashboard (T796), a card dispute that arrives with no reply-by date and so does not block a refund (T785), and an unpaid payment left open at Stripe after its pick ended (T953).
- **Missed emergencies.** After a homeowner is asked for a name and address, a reply such as "Joe 400 smoke everywhere" can be read as a street address, so no 911 text goes out. It looks the same as a real address on Smoke Tree.
- **Phone numbers kept too long.** A number proven with a code in the web chat, with no request after it, has no delete date yet.
- **One person.** The app allows one owner, and nobody covers for them. An owner whose only sign-in method is a passkey can't reset a forgotten password, so they need an authenticator app too.
- **Checks on `main`.** Each change is tested on its branch before merging. The nightly full run on `main` has been off since December 19.
- **Security.** A few security follow-ups are tracked privately with the owner. No outside person has tested its security.

## Reviews still owed

- **A lawyer:** every legal page, the texting consent and the business terms. All are drafts written with AI research.
- **A native Spanish speaker:** every Spanish page and text, the safety texts first.
- **A person using a screen reader:** the script is in [a11y.md](a11y.md).
- **The state contractor board:** which license class covers garage doors.

## Engineering debt

- Many functions report a database failure without logging the cause.
- About 50 product source files are over the project's own limit of 800 lines. `scripts/check_file_size.py` lists them and stops them growing.
- Section 3 of [architecture.md](architecture.md) names some tables wrongly and leaves others out. The files in `migrations/` are right.
- Code comments carry build task and decision numbers that mean nothing to a newcomer.
- Test fakes and helpers are copied between files, and a few browser tests sometimes fail by chance.
- Build history sits beside the product. The [README](../README.md) says which folders to ignore.

## What it takes to finish

Read from `STATUS.md` and `kit/state.json` on the branch `claude/kit-state`, December 25, 2026. The build is paused, and only the owner restarts it.

- **118 of the 1,019 tasks in `kit/tasks.json` are not done.** 51 of them build or connect parts of the product. The rest are tests and tools, documents, clean-up and approvals.
- **By the build's own count, 481 of 737 written requirements are complete on paper**: every task that names them is finished and their planned tests pass. 251 are partly done and 5 not started. Privacy (11 of 32), fees (21 of 52) and security (24 of 55) are furthest behind. Read 481 as an upper bound. The count does not check that running code uses the feature, and the table below lists 11 counted requirements that running code does not fully meet. Nothing has been tested against a real outside service. The count can't move at present, because the nightly run it depends on has been off since December 19.
- **17 build tasks are marked as blockers for going live** ("Gate C blocker" in their text), T943 and T946 among them.
- **Then, in order:** open test accounts (the owner's step, T127), connect each real vendor in test mode (T129 to T134), run the test site and rehearse a restore on it (T135 to T139), simulated bad days (T234 to T243), final review (T140 to T142), the owner's walk-through (T144), going live (T145) and the first real charge (T146).
- **Outside the code:** form the company, get the legal and Spanish reviews, buy licensed photos to replace the AI-made ones, and choose a host.

The cost of finishing is not recorded anywhere here.

These 11 requirements count as complete, but part of each is missing from the running product. No unfinished task names any of them yet. There may be more: nobody has checked the rest this way.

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
| WEB-021 | The notice on the business page when the owner is away. The page says it shows one. |
