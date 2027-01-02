# For Casey's review

These are decisions Claude made on its own and logged so the build never waits (`BUILD_BRIEF.md:542`). Older entries below may have been superseded by a later decision (the own-or-rent question, the 12-month price lock and then any price lock (D-1494), the 1-business-day reply, the call window, the heat text and 211 lines); the spec in `docs/spec/` and the latest `D-###` win (D-482). None of them blocks anything. Each item names its entry in `docs/decisions.md`, which has the exact source lines. The ones most worth a second look come first.

## Your December 27 fix packs, made again as tasks (D-7732, December 31, 2026)

The pack files are gone, so the plan now holds them as tasks T1197 to T1310 (T1219 is left out). They run after the war-games retest and before the rest of the build. The fee is 7% of the quote, at least $25 and at most $299, in the rule papers. The code still charges the old fee until T1206. The build is still paused. Nothing here holds it.

**Please confirm.** These were rebuilt because the text was lost:
1. The eight checks before going live (`docs/pilot-checklist.md`). An open critical or high problem still blocks. No lawyer and no outside security tester has looked at Laftly. Five older to-do items no longer hold going live: security scope, a stand-in for you, the list of robot keys, the card-security form and the vendors' data agreements.
2. 29 tasks come from a title or part of the text only. Each one says so.
3. One addition to your rule about restrictions: it also gives way to protecting someone's money or private details.

**Kept as it was.** Nothing recorded from you says to change these. Say the word:
4. CANCEL by text still only stops texts. The pack note reads "CANCEL also closes the job (likely)". For now the customer is told plainly that the request is still open.
5. Quiet hours for texts still use the stricter of Arizona time and the phone's area code. Emails go at once, day or night.
6. A sign-in method added later waits 72 hours, unless a code went to a phone already trusted.
7. Charging still stops when the money records don't match. An unread alert no longer stops it.
8. Your "war games go" stop stays for the planned rounds. Practice games on fake data run without it.
9. You still get an alert when a handyman re-prices a job.

**Decided for you.** Say the word to reverse any:
- Changed: oven, stove and cooktop repairs can no longer be quoted as a visit. They need a price or a range, because your list doesn't name them.
10. The sign-up code goes to the phone the business types. Until the contact on its license is confirmed, the quote card says so and the business can hold one accepted job at a time. If that contact never answers, the card keeps saying it.
11. A trip fee is at most $150. Project jobs such as remodels can't be quoted by the hour. The top of a range is at most 3 times the bottom, or $200 above it.
12. On the website, a job nobody covers yet reads "Leave your email and we'll tell you if that changes" until there is an email to write to.
13. Texted repairs such as "It's clogged" now reach the business. A bare "It's <name>" may too.
14. Junk removal is on, for bulky items and cleanouts.

**Two questions, whenever you like.**
15. May pest control be named on public pages, as "licensed pest companies"? It stays off them for now, because of an open question about Arizona's pest law. That question is in the research list.
16. An idea, not built: should the weekly opt-out alarm wait until at least 5 people opted out? Today one person in a week of 20 sets it off. The alarm will show the count, so you can judge.

**Not checked.** Free research, no lawyer, in T1155: a percentage as the fee, some license classes, the city's junk-hauling rule, and licenses for locksmith, carpet, tree, car, RV and golf cart work. Until it is answered, an unclear class gets no such job.

## War games, played again on a repaired copy (D-7731, December 31, 2026)

You asked for a fix round and then another game. The worst fixes were tried as a prototype on private copies, and new players tested them. The prototype is not in the product. The build is still paused.

- **Website customers told who accepted:** 0 of 13 before, 21 of 23 after (18 without a second try).
- **Customers by text:** 20 of 20.
- **Contractors who reached a second paid job:** 9 of 20 before, 14 of 20 after.

The plan gains six tasks, T1191 to T1196, and small additions to 32 planned ones.

Decided for you. Say the word to reverse either.
20. **The website takes requests even when texting is live.** It shows a "Text us" button first, then "Or ask here". This replaces the old rule that people had to text.
21. **A contractor with a checked state license gets the no-license jobs it ticked, handyman jobs too, without being on the city list.** The page tells it that its own city business license is its responsibility.

## War games: what was found and what is now planned (D-7730, December 31, 2026)

You asked for the war games to be played before the build is done, and for the problems and fixes to go into the plan. That is done. The build is still paused; it starts again only when you say so.

**In short.** 488 findings held up when a second person tried them. 11 were critical. The plan gains 99 tasks that fix or tighten something, one retest and one check, and 44 waiting tasks were changed. The early fixes run first, on fake data. The rest of the build waits for the retest. Your December 27 fix packs were not in the plan then; D-7732 made them again as tasks. The record is `docs/handoff/war-games-2026-12-31.md`.

**The worst ones, now fixed first:** a gas warning text could get lost (T1090) or wait two minutes (T1091); everyday Spanish for a gas smell was missed (T1092); a threat reported after the pick reached nobody (T1093, T1094); a second request could go to no business (T1096); a business could pay and get no address (T1098, T1099, T1100); deleting your data left the job running (T1101); nobody could pick a water heater quote (T1103); a pause didn't follow the license to a new account (T1105).

Claude (Fable) decided the rest for you. Say the word to reverse any of these.

**Need your yes. Nothing changes until then.**
1. `CLAUDE.md`, `docs/sources.md` and `BUILD_BRIEF.md` still carry the old fees and a paid lawyer, a paid tester and insurance before go-live.
2. War games still wait for a competitor review and your typed go. They could run after each big block on fake data.
3. Most of the build waits for you to open the vendor accounts, though most of those tasks never use one.
4. Should a second person have an owner sign-in? Today there is one, yours.

**Decided for you.**
5. Refunds run by themselves. "I couldn't reach them" asks the customer, then refunds on a no or after 48 hours of silence. "This wasn't a real job" refunds at once. You get one alert at a business's third refund in 90 days.
6. A business waits 4 daytime hours after opening the details before it can press "I couldn't reach them" (1 hour for an emergency). You had said any hour.
7. A business sees the customer's details for 180 days, not 90.
8. Small bank disputes are left to you instead of being answered automatically. The amount is a setting.
9. The site never closes itself when you are away. Alerts reach you by email, and the serious ones also by an automated call, never by text.
10. If a hired business's license lapses, you get the alert. Past customers aren't written to.
11. A customer can't keep one named business off her request.
12. A few small fee cases aren't chased. Ask for the list.
13. Quotes don't say whether a business is insured, since you put insurance off.
14. Weekly work pays 7% of four months, your rule: a $160-a-week cleaner pays $194.13. A lower cap for regular work is possible.
15. One line on Help could say who pays: "Businesses pay Laftly when a customer picks them. You pay nothing."
16. When the state's license list is down, businesses keep working on their last good check for 7 days, accepting jobs included. You had approved 72 hours.
17. A safety report you haven't opened after 24 hours stops new jobs to that business until you open it.
18. Before customer accounts are switched on they get their own war game and free scans, not a paid tester or a lawyer.
19. When a phone-only account is closed after 90 days unused, its old requests can't be opened with a code to that phone, because the number may belong to someone new. If that person asks, you delete or send her data from your owner page.

**One to send out when you like:** T1155 writes a research brief on the 7% fee and Arizona law. Bring the answer back before the first live charge.

## Remaining work (D-7717, December 29, 2026)

The [reviewed plan](gap-amendment.md) schedules inactive-account cleanup before the build finishes. Record the first live account date and the 12-month deadline in R-53. Before recovery rehearsal, record acceptable downtime and data loss. Before opening any affected service, settle emergency and language coverage, owner backup, phone clearance and pilot limits. The decision is reserved. The automated build stays paused.

## Runner input checks (D-7710, December 27, 2026)

Unreadable transcript lines cannot supply review evidence. The runner still reads later records, ignores negative and non-integer token counts, and distinguishes an absent task list from an empty one. Approval and spending rules stay in place.

## Published migration order (D-7709, December 27, 2026)

You approved a separate scheduling correction. I split out the offline timing calculation so the account work no longer puts older database changes behind newer ones. The full exercise still waits for the drivers and approvals and remains required in all three rounds. No database change is needed.

## Contact sharing and customer accounts: what is decided and what is yours to do (D-7705 to D-7707, December 27, 2026)

You asked for both. The plan is written and nothing is built. The 40 new steps wait behind your account checkpoint, so nothing changes until you restart the build. The whole plan is in `docs/accounts/README.md`.

**In short.** When a customer picks a business and it accepts and pays, the business gets one real way to reach them, in place of the masked call line. A customer can also save a request to a free account. Business people set up a second sign-in step before they can accept a job.

1. **Restarting the build.** It stays paused until you say so.
2. **The question for Twilio.** Don't send the old one. It said a business never gets the customer's number, and that is no longer the plan. Send the corrected one, `docs/handoff/Twilio_question.md`, once this change is merged, and save their answer. If they say no, customers share an email instead of a phone number. The masked line does not come back.
3. **One contact, not both. Decided (D-7707).** You asked for Fable to answer this and the next three. The customer picks phone or email, with phone listed first. If businesses can't reach people on more than 15% of jobs in the pilot, sharing both comes back as an extra box the customer can tick.
4. **What customers are told about money. Decided: keep it (D-7707).** Customer pages, texts and emails say only "Free for you." The customer terms, the privacy policy and the texting terms each say once: "Businesses pay Laftly when a customer picks them. You pay Laftly nothing." No amounts.
5. **A security test by an outside company. Decided: a small pilot first (D-7707).** Start in one town, with no paid ads and accounts switched off, and don't pay for a test yet. Look at the pilot scorecard at 50 requests or 60 days. Pay for the test before you switch accounts on, and in any case before a second area, 200 requests or the end of the pilot. **Yours to do then:** choose, pay and sign with a tester. Ask for about five days on the test site, with the source code and fake data only, covering customer and business sign-in, account pages, the guest page, who can see a customer's details, the owner portal, and the Twilio and Stripe messages. Ask for a written report and a retest of anything serious.
6. **A lawyer. Decided: one paid review, before accounts are switched on or the pilot ends (D-7707).** It doesn't hold up the pilot. Until then, launch rests on Twilio's written yes and your own recorded decision. If Twilio says no or isn't clear, launch with email only, which costs nothing. **Yours to do then:** find, pay and sign with the lawyer, and send everything in `docs/legal/`. Ask about giving a business a number the customer gave for texting, whether the pick page is enough for the business to call or text, the wording about who pays, the refund terms, and the promise to delete unused accounts after 18 months.
7. **Phone numbers to buy at launch: 1, not 10.** The other nine were for masked calls. The one left is for safety calls and calls to you.

**Decided for you, so you know:**

- **Refunds.** The business presses "I couldn't reach them" within 72 hours, and we ask the customer. If the customer doesn't say they talked, the fee comes back 96 hours after the job was released. You are asked only when a business has a third refund or more in 90 days and those are over a quarter of its paid jobs. If you don't answer in 7 days, it is paid.
- **Nobody can unlock an account, not even you.** Someone who loses everything makes a new one. This stops a caller from talking anyone into opening it.
- **Unused accounts are deleted after 18 months.** The step that does it comes later and must be in place within 12 months of the first real account (R-53 in `docs/risk-register.md`).
- **Accounts are in English at launch.**

## Garage doors are on at launch (D-7629, December 23, 2026)

You asked for this. Fable worked out the license rule. Nothing below waits for you.

- **Why it was off.** Arizona's contractor rules have no license class with "garage door" in its name, so the build kept the trade shut until someone confirmed a class.
- **What we found.** The seven Arizona garage door companies we looked at showed the Finish Carpentry license (CR-60) on their Thumbtack profiles. Its rule text covers "metal doors" and "automatic door closers". One was also seen with a general residential license (B). These are badges on Thumbtack, not state records, and seven is a small sample.
- **The rule now.** Garage door jobs go to businesses whose state record shows Finish Carpentry (R-60, CR-60), Carpentry (R-7, CR-7) or a general residential license (B, B-3, KB-1, KB-2). Handymen don't get these jobs, because springs and cables are dangerous, and the app now checks her words for that, in English and Spanish. A handyman can still replace a rubber seal or trim. A new outlet for an opener goes to an electrician.
- **Other states.** This list is Arizona's. Each new state needs its own list before garage doors opens there.
- **What the homeowner sees.** Six short questions and up to three photos. The spring question and the photo requests tell her to look from the floor and not to touch the springs or cables. Nothing tells her to fix anything herself.
- **You decided, December 24:** garage doors are "going to be treated just like any other service." So the trade opens like the others and does not wait for the state's written answer, and there is no separate 911 text for garage door injuries (your October ruling stands).
- **Worth checking before launch, like any license question:** ask the Registrar of Contractors, "Which residential classification covers installing and repairing residential garage doors, springs and openers? Does it also cover a hard-wired opener, and the low-voltage wiring for its wall button and safety sensors, or does that need R-11 or R-67? Do R-61 and R-62 cover garage door work within their limits?" If they name a different class, changing the list is one line.
- **Still off:** junk removal.

## City license numbers are no longer mistaken for phone numbers (D-7653, December 24, 2026)

Fable decided this for you; nothing needs you now.

- **What was wrong.** The sign-up form checked a city license number the way it checks a business name, so a real number like "2024-00123" was refused as a phone number.
- **What it does now.** The field takes letters, numbers, spaces and - / . #. It refuses a web address, an email address, or digits that are a real phone number.
- **One new sentence on the form:** "Use only letters, numbers, spaces and - / . # in the city license number." It is in English only, like the form's other error messages.

## When "safe" ends an emergency hold (D-7635, December 23, 2026)

Fable decided this for you. It changes wording you approved earlier, so please read it; nothing waits for you.

- **What changes from what you approved.** After a gas, smoke or fire message we hold the job until she says she is safe. You approved letting a plain "ok" or "yes" count (D-128, "Fix it all"). They no longer do, because "ok" may only mean "got it".
- **Why.** "I'm ok but my son isn't" used to end the hold. Adding more danger words did not fix it. Now a reply counts only when we know every word in it: "we're safe", "we're all fine, thanks", "my kids and I are safe". Anything else, a typo included, keeps the hold.
- **What it costs.** Some honest replies are asked again, like "we're safe, my husband shut off the gas". She replies SAFE and it goes on.
- **A new text, sent once:** "Laftly: We can't send help. If anyone is in danger, call 911. Your request waits until you reply SAFE." If she answers it with only "ok" or "yes", it goes one more time.
- **A new reminder after 24 hours:** "Laftly: Your request is waiting. Reply SAFE when everyone is safe."
- **The Spanish is a draft** for the native speaker: "Laftly: No podemos enviar ayuda. Si alguien está en peligro, llame al 911. Su solicitud espera hasta que responda SEGURO." and "Laftly: Su solicitud está en espera. Responda SEGURO cuando todos estén a salvo."
- **Add both texts to the fire and gas desk check,** with the 911 text.
- **Two faults found on the way, both fixed.** "I'm safe" was read as a name and cut, so it never counted. After HELP, SAFE went to your help inbox and did not end the hold.

## What counts as reading a homeowner's details (D-7623, December 23, 2026)

Fable decided this for you; nothing needs you now, but it narrows the plain wording of a privacy rule, so tell us if you disagree.

- **The rule** says every read of a homeowner's stored contact details is logged. Four places open a stored email or name without logging it. Three check whether an address she typed matches the one on file. One removes names she gave us from text before the AI sees it.
- **The decision:** these don't count as reads, because the detail never leaves the locked part of the app and nobody sees it. Anything that hands a detail to another part of the app or to a person is still logged.
- **The safeguard:** a new test fails if any other code starts opening these details without being on the list.

## Code files can't keep growing (D-7613, December 22, 2026)

Part of the clean-up you approved; nothing needs you.

- **A size limit on code files.** No file may pass 800 lines. The 68 files already longer get a little room for small fixes and can't grow past it. They come off the list as they are split.
- **Eleven waiting tasks had out-of-date database file numbers.** Two of the numbers were already taken, so those tasks would have failed. All eleven have new numbers, and a check now catches this.
- **The fee on an hourly estimate is better protected.** Two new checks prove that a mistake in it would be caught.

## The old name is out of the code (D-7603, December 22, 2026)

Fable decided this for you; nothing needs you now.

- **The code, settings and database now say Laftly.** You left the choice to us, and Fable ruled that the rename could go in as one reviewed pull request while the build is paused, instead of waiting for the build to do it.
- **What keeps the old name:** history records, the original source files, the GitHub repository and the build's own outside names. You rename those last ones by hand near launch. The pilot forms and messages in `docs/pilot/` also still say "Ask Hava"; change them before you send any of them to anyone.
- **A task the build still has to do:** T1011 adds a check that stops the old name from coming back. "Accounts done" waits for it.
- **A rule that reads wrong:** `docs/governance.md` line 17 says only build tasks change the build's own tools, but line 32 and the checks also allow a reviewed plan change like this one. The wording should be fixed in a later plan change.

## Privacy, intake and Spanish fixes from the outside review jobs 14 to 16 (D-5399 to D-5402, November 22)

Fable decided these for you; one item is yours to look at when you have time.

- **Your look, when you have time: the Spanish texting line on the Spanish home page (D-5402).** Once texting is live, the English home page shows our number with "Reply STOP to opt out". A required check says the Spanish page must then say PARAR too, so the Spanish page now shows the number with a draft Spanish line (T725). It is a draft like all our Spanish until the native-speaker review.
- **Kept words go when they should.** A stop for a child under 13 now also deletes the words kept from the child's messages (T818). The daily clean-up of leftover photo files can no longer stop for good after one bad day (T757).
- **Feedback is cleaned before it is saved.** A phone number, email or street address typed into feedback is removed before it is stored or shown (T819).
- **"Download my data" is complete.** The file also lists withdrawn quotes (marked), each job description, her answers to our questions (not her name or address), her feedback and her STOP, HELP and START texts, only from when her record began (T820). The privacy policy says so, and mentions the email link for people who opted out of texts (T822).
- **5-year records.** After 5 years with no message, an old START record and the person's help-request records are deleted with the rest; an opt-out record that still blocks texts stays (T821).
- **Questions asked at most twice.** "How soon?" ends as "Not sure" (treated as "in the next few days"); the emergency question ends as regular; if the name and address can't be read twice, we stop asking and wait; her next usable reply sends the request out. A phone number or "5pm" is no longer read as a house number (T823).
- **Short first texts keep their words.** A request like "sticky door" now keeps those words for the business once the ZIP opens the job (T716).
- **"Close which?" expires after a day,** so a later "ALL" can't close jobs by accident (T824).
- **Spanish trade names.** Spanish texts will name the trade in Spanish (plomería, not plumbing) (T825). Known gap: business notices stay in English; a per-business language setting is not built.
- **Spanish wording fixes** in the refund and reminder texts and on the Spanish pages (T799, T826). One change from the review: "Esta línea" would make the business sign-up reply cost 3 text segments instead of 2, so it reads "Este canal de textos" instead.
- **Spanish home request box:** left as it is for now (Fable).

## Opt-out timing fixes from the outside review job 12 (D-5382 to D-5385, November 22)

Fable decided these for you; nothing needs you.

- **A text could slip out right after someone opts out.** The sender checked the opt-out list, then took the text and sent it. An opt-out landing between those two steps still got the text. Now it checks the list again right before handing the text to the phone company; if she opted out, the text is dropped. A STOP that lands in the last instant before the send counts as coming after it, as it always would (new task T817).
- **A late START could undo a newer STOP.** If a START text failed and was retried after she had texted STOP again, the retry could take her off the list. Now a START only takes her off the list if no STOP came after it; when the order is unclear, the STOP wins (T817).
- **Invisible characters.** A hidden character inside "stop texting me" (some phones and pastes add one) stopped it counting as an opt-out. Those characters are now ignored (T817).
- Smaller: a millisecond timing slip in the quiet-hours check is accepted as harmless; the stage cleanup notes that an unused quiet-hours helper has no live caller.
- **Website footer (D-5386).** The site-polish task (T609) stopped because an older test allowed only the four "Homeowners" footer links, while the design adds a second column (For businesses, Español, Terms, Privacy, Accessibility). The test now checks both columns exactly, and the "Get quotes" link on How it works under its new name.

## Pre-flight fixes from the outside review job 10 (D-5331 to D-5335, November 22)

Plan corrections only; nothing needs you.

- **Delete or copy by email link, for a number that opted out of texts.** The plan said to build it with no new database table, which could not work. It now gets one small table (IDs and times only). Opening the link in the email only shows a page with a button; nothing happens until the person presses it, so a mail scanner that opens links can't delete anyone's data (T804). The rule for update emails now says they may carry this one link, never a code.
- **Round 1 (D-5339), your call through Fable:** the email link is only for a request made after signing in to the portal, and only to an update email she has confirmed; the help form answers exactly as before, so it never shows whether a number opted out. A new small task (T816) writes the email itself.
- **Round 2 (D-5340):** an update email now counts as confirmed only when she taps the link in that email, not a button on her quote page (as the texting rules always said). The email link never hands out a copy of her data: it confirms the request, and she downloads the copy after signing in.
- **The photo step in texting (T675)** is about 1,300 lines, not 800. Its first try stopped partly over size; the size is now a guide, not a stop.
- Smaller: a test description still said an opted-out number gets the HELP reply (it gets nothing but the opt-out confirmation, D-5280); T716 keeps a shared card type unchanged; T778 gets a realistic size; T518's prompt no longer claims a payments file it gave up.

## Four security fixes from the outside review (D-5313 to D-5317, November 21)

Casey asked Fable to decide these; nothing needs you now.

- **Shared inbox: Confirm works again.** While a person's inbox is marked "This inbox is shared", every press of "Confirm and pay" was refused, so that business could never confirm a pick. T810 builds the missing step: the Confirm page has a "Text me a code" button, and each press needs its own fresh code from the person's own phone. A wrong or missing code charges nothing. Later option, not built: let the code typed when opening the Confirm link count for the first press too, which saves one text. Say so if you want it.
- **A stolen login can't borrow a fresh code.** Changing an address, a phone, a role, a saved card, the monthly limit or auto-confirm needs a code from the last 5 minutes. That code counted for every login of the same person, so someone holding a stolen login could act inside the real person's 5 minutes. Now it counts only in the login where the code was typed (T812, T813). The rule's wording in the spec gets the same words once two steps now running finish.
- **Email-only businesses can confirm from the email.** A person with no phone that gets texts now gets the Confirm link's code by email, as the rules always said (T811). It is never emailed while the inbox is marked shared. This works against the test stand-in now; the real email account is part of the live-launch checklist.
- **A double tap shows the result, not an error.** Pressing a used email button a second time showed "not found". Now a second "Send quote" shows the job page with the quote as sent, a second Confirm press opens the Confirm page again, and every other button shows "This link was already used. Open your portal to see where things stand." (T814, D-5320). Nothing happens twice.
- **One risk left on purpose.** A person with no phone that gets texts gets the Confirm code by email. If their sign-in email is itself shared with other staff, anyone reading it has both the link and the code and can confirm and pay. The rules allow this (SEC-004), and such a person can't mark the inbox shared until they link a phone. If you want to close it, the choice is to require a phone for every Confirm; say so (D-5320).
- Also: the repeat-customer check gets a test for the exact case found (a past paid pick on an "also" job of a closed request, T745).

## Owner health page: what "Right environment: Yes" does and does not prove (D-5128, D-5132, November 21)

- **What happened.** The owner health page (`/owner/health`, T304) lists each secret the site needs with three answers: Set, Reads correctly, Right environment. The site checks its settings once, when it starts, and refuses to start on a bad one.
- **What it means.** "Set" is exact: a missing or empty secret shows No. For the Stripe secret key the other two answers are checked at start too. For the Twilio token, the Resend key, the Stripe webhook secret, the ID secret and the database address, the start check only makes sure the value is not a Stripe key from the other environment. So a Yes there does not prove the secret belongs to the right account: a token copied from another Twilio or Resend account would still show Yes, and the first text or email would fail instead. The account names shown under the table are checked against your allowed list, so compare those when in doubt.
- **Nothing needs you now.** If you want a real per-vendor check behind each Yes, say so and it becomes its own task.

## Help replies: the first version texts homeowners only; email replies come in a later step (D-4726, November 19, open)

- **What happened.** The owner help page (T530) lets you answer a help request. The rule says a reply goes by text to a homeowner who can be texted, and otherwise by email, always by email to a business on email. Texts to businesses are not sent yet, and nothing stores the address of someone who wrote to the help email.
- **What changed.** T530 now sends a reply only by text, and only to a homeowner who agreed to texts. For anyone else the page says plainly that the reply must go by email for now, and sends nothing. Two later steps in Phase 2 add the rest: T742 keeps the address of someone who writes to the help email (locked in the vault, deleted after 30 days with their message), and T740 adds the email replies and texts to businesses once business texts are sent. People who use the help page's form give no address, so they can only be answered if they write again.
- **Open until T740 merges.** Until then, answer a business, a help email or a homeowner who can't be texted from your own mailbox.

## Backups: a new encryption library with one dated exception, and the test machines pinned (D-4707, D-4708, November 19)

- **What happened.** The nightly backup step (T109) stopped: the encryption library it needs, `age`, uses a small helper that is no longer maintained, and our dependency check refuses that. The newer `age` release is worse: it brings in a part with a known security problem.
- **What changed.** T109 uses the older `age` release and adds one exception to the dependency check, for that unmaintained helper only. The helper runs only while the code is being built, never when the site runs. The exception has a review date, January 31, 2027, and a test fails the build if the helper ever reaches us any other way. The part with the security problem is never allowed. The backup can be opened only with your offline key, as before.
- **Also.** GitHub's test machines moved to a newer Ubuntu that has only a newer version of the database tools. A small step (T724) keeps the test machines on the previous Ubuntu, so the backup tests use the same database version as the live site. A later change will install that version on newer machines before GitHub retires the old one.
- **Nothing needs you now.**

## Home page copy check: it now waits for the home page rewrite, and the two consent questions are settled (D-4669, D-4709, November 19)

- **What happened.** The step that checks the site's words against the approved copy file (T161) stopped: the home page does not yet show several approved blocks, and that step may not change the page.
- **What changed.** The home page rewrite (T593) now also puts the third "keep it fair" line and the business text and fee lines on the page word for word, and T161 checks every home and footer block after it. Two blocks are left out of the check on purpose: the texting consent line (it shows only with the texting number, after Gate C) and the business email line (it belongs on the business page).
- **Settled (D-4709).** The home page's texting consent line (`docs/copy/site-copy.md:23`) keeps its words. It only ever sits next to the texting number, so it speaks to people who text in; the chat has its own consent text above the chat box, and the texting terms the line links to cover both ways in (texting us, or typing your mobile number and the code in the chat). A new step (T725) now puts the texting number and this line on the home page together, only after Gate C, with tests that the number never shows without the line. The Spanish home page shows neither until a Spanish version of the line is written.
- **Nothing needs you now.**

## Texting records: the daily 5-year cleanup is built, and an opted-out number's locked phone stays (D-4387, D-2208, November 19)

- **What happened.** The daily cleanup (T563) now removes, 5 years after a number's last message, its consent records, old opt-out records and message logs, and then the locked phone number itself unless the number opted out. It checks the opt-out list again under the per-number lock right before it removes the phone.
- **Worth knowing.** A number that opted out keeps its locked phone past 5 years, so the opt-out survives a key change. The privacy policy says we keep the phone 5 years; you may want it to say opt-outs are kept for as long as needed to honor them. During a key change a phone is kept until the change finishes, then removed on a later day.
- **Nothing needs you now.**

## Texting opt-outs: the 5-year cleanup of old numbers now re-checks the opt-out list under a lock (D-4418, November 18)

- **What happened.** The daily cleanup that removes a phone number 5 years after its last message (T563) stopped: it checked whether the number had opted out a moment before removing the phone, so an opt-out in that moment could be missed.
- **What changed.** A new step (T701) makes every opt-out and the cleanup take the same per-number lock, and the cleanup checks the list again under it before removing the phone. The cleanup never reads a phone number to do this; while a key change is under way it simply keeps phones until it is done.
- **Worth knowing.** Opt-outs are matched by a coded fingerprint of the number, and those fingerprints are never redone when the fingerprint key is changed (an earlier decision, D-2208, assumed they were). So retiring an old fingerprint key today would quietly drop every opt-out made before the change, and those people could be texted again. A new step (T702) makes the server refuse to start if anyone tries, and the rule is now written into the key-change requirement (PRIV-024). Redoing the fingerprints so an old key can be retired is not designed yet; until then old keys stay in place. To keep the cleanup working through a key change without ever reading a phone number, each kept number's fingerprint is now stored under every key in use (T702). The catch: if a fingerprint key ever leaked, it could not be retired until the redo exists, and every kept number would still carry a fingerprint under it (phone numbers are few enough to guess against a leaked key). **Open item:** designing that redo is what a key-leak response needs; it is not owned by any step yet. Separately, in one rare order (the person opts out at the very moment the cleanup removes a 5-year-silent number) the opt-out still lands and the number is still never texted, but the kept copy of the phone is gone; that copy would matter only to the redo above.
- **Nothing needs you now.**

## Business account emails: four of them had no words yet, so the step that sends them now writes them (D-3687, November 14)

- **What happened.** The step that emails businesses about account events (T329) stopped: four of its emails had no words written anywhere (an old address told its notice address changed, the owner told after-hours emergency requests are off, the other addresses told one address is bouncing, and the owner told a team member linked a phone).
- **What changed.** T329 now writes those four emails itself, in English and Spanish, with the usual plain-language checks and two independent read-throughs. The phone-linked email tells the owner the phone works only after they press Approve, with that button's link.
- **Nothing needs you now.**

## Business sign-in, portal, email links and sign-up: three stuck steps split into smaller ones (D-3674, D-3675, D-3676, November 14)

- **What happened.** The steps that put the business portal, the email action links and business sign-up online (T300, T301, T302) all stopped on planning gaps. The test server could not send a sign-in code or read the locked contact store, so no signed-in business page could be tested in a browser; most email links had nothing they could change yet (no saved "away" time, no saved Confirm deadline for "Hold", no way to link a phone from a web page); and sign-up was far too big for one session and also put the "send a sample pick" step in sign-up, where an earlier decision (D-462) had moved it to the first real job card.
- **What changed.** A new test-tooling step (T452) starts a second test server that has fake code-sending and contact-store keys, so browser tests can sign in; the existing test server is left exactly as it was. The portal step keeps its pages and security tests, and its end-to-end tests move to T454. The email-link step now serves every link's page but only the quote form acts ("Approve" stays with its own step, T399); Pause, Resume and "Ask about a charge" (T455), Hold and Away (T456), Busy (T463), the Confirm link's code step (T457) and "Link this phone" (T458, where a phone a team member links still waits for your approval) follow, each with what it needs stored first; a small reader (T453) gives the quote form the job's quote rules. Sign-up is now six parts in order (T302, T459, T460, T461, T462, T464): the service area is asked before the email code, because a correct email code switches the business on; the inbox check and the job-types step come right after the first sign-in; the sample pick stays at the first job card.
- **Worth knowing.** Two gaps were noticed and not fixed here: no email yet carries any of these action links, and the HOLD, AWAY and BUSY text words have no handler. They are recorded in D-3675 for the next planning check.
- **Nothing needs you now.**

## Runner: two tasks may now share a part of the app, unless its notes file is full (D-3303, November 12)

- **What changed.** At 19:31 UTC only 4 of 7 lanes were busy because every waiting task touched a part of the app (a crate) another task was already changing. The runner now lets two tasks work in one crate at a time instead of one, except in a crate whose notes file is already at its 120-line limit, which still takes one at a time (today that is businesses, intake, messaging, payments, picks, portals and quotes, so the gain is mostly in the other crates). The most urgent waiting task still keeps a place in its crates. If more than 1 merge in 5 needs an extra session over the next 10 merges, or the checks start queueing, the overseer sets it back to one (`crate_cap` to 1 in `kit/runner.json`). Nothing needs you now.

## Runner: seven lanes, and two lanes never work in the same part of the app at once (D-3269, November 12)

- **What you asked.** "Okay, so go ahead and do whatever we need to do to make that all work properly", for running seven tasks at once without the merge collisions.
- **What changed.** The runner now works up to seven tasks at a time (it was five). It no longer starts a task in a part of the app (a crate) that another running or merging task is already changing; it picks a task elsewhere, or that lane simply waits. The most urgent waiting task keeps its parts of the app reserved, so smaller tasks cannot keep jumping ahead of it. Before, it only preferred another part, and about 1 task in 5 still needed an extra session to merge, nearly always over the same two shared files: each crate's notes file and its list of public names.
- **Also.** When two tasks each only added lines at the same spot of one of those shared files, the runner now keeps both additions itself instead of sending the task back for an extra session, but only if the notes file stays within its 120-line limit and, for the list of public names, only for plain re-export lines that Rust's formatter leaves as they are. Anything else goes to the extra session as before.
- **And.** Seven lanes writing the runner's shared record at the same moment collide more often. A run that keeps losing that race while other runs are writing now just ends and lets the lane be refilled; it no longer counts as a fault, so busy moments alone can't drop the runner back to one lane (that happened at 15:19 UTC today). If nothing else wrote meanwhile (so the writes are failing for some other reason), it still counts as a fault, as before.
- **Worth knowing.** Because tasks in the same part of the app now wait for each other, seven lanes will sometimes run as fewer when most ready work is in one or two parts (payments and portals have the most). The usage limits still apply as before.
- **To undo.** Set `exclusive_crates` to `false` or `lanes` back to 5 in `kit/runner.json`.
- **Nothing needs you now.**

## Job cards had nowhere to keep the card she approved; it is now stored for 3 years (plan change, D-3189, November 12)

- **What happened.** The step that sends job cards to businesses (T251) stopped and reported a planning gap: once a homeowner approves her card, or the 30-minute wait ends, nothing in the app still holds the card text or her description (Ask Hava deliberately never stores the raw texts). The business job page and the quote form had the same problem.
- **What changed.** A new step, T411, stores for each job her description with contact details already removed and each card she was shown, for 3 years, which is what the existing rule "job text is kept with contact details removed, for 3 years" (PRIV-008) already asks for. It is deleted after 3 years and by "Delete my data". The cards step (T251) and the intake order (T162) now read and write it, and the quote form shows the approved card from it. The raw texts are still never stored.
- **Gap found on the way, now fixed in the same step.** "Delete my data" removed photos only from the first job of each conversation; T411 now deletes the stored text and the photos of every job in every conversation of hers, open or closed.
- **Known gaps, not fixed yet, no owner.** If one conversation turns into two emergency jobs, only the first is released to businesses at once. And a job the homeowner chose as an emergency without a 911 word (a burst pipe, say) gets the regular pick windows instead of the 60-minute emergency ones, because those read a different flag. Both are logged in D-3189. (The cards themselves now go out at once for any emergency she chose.)
- **Decided for you (by the Fable agent under your Nov 11 standing rule).** Store it, with these limits: only text the scrubber has already cleaned can be saved; a card goes out only if it matches, character for character, the one she approved; only the card sender, the intake steps and the business job page read it; it never appears in logs.
- **Nothing needs you now.**

## Runner: a finished task frees its lane about 25 minutes sooner (D-3141, November 12)

- **What happened.** When a task's change merged, the runner only marked it done after warming up and running the start-up smoke test, about 25 minutes later (T388: merged 22:53, marked done 23:19 UTC on November 11). Meanwhile its lane and every task waiting on it sat idle.
- **What changed.** The runner now marks merged tasks done in its first minute, by exactly the same rule as before (all three checks green on the merged code, and the merged code identical to what was tested and reviewed; otherwise main is marked broken and reverted as before), and starts the freed lanes at once.
- **Not done, and why.** The GitHub merge queue first planned under this number cannot work here: GitHub ignores the setting that lets two changes both add to the decisions log, so every pair would conflict. Updating only the oldest waiting change first is noted as a later improvement.
- **Nothing needs you now.**

## Lanes stop waiting for a fresh 10-minute check after plan and notes merges (D-3156, November 12)

- **What happened.** Before taking new work, a lane checks that the main line is healthy (about 10 minutes). Since yesterday it could skip that when only finished tasks had merged since the last check, but a plan change, a runner fix or a hand-off note merging still made every lane run the full check again. This morning that left lanes idle for about 35 minutes while 20 tasks were ready.
- **What changed.** Those merges now count too, but only when GitHub shows that the exact same code already passed all three checks (Ci, Twin, Ally) before it merged. If the code differs at all, a check failed or is missing, or GitHub can't be read, the lane runs the full check as before. A full check still runs at least every 6 merges and every 6 hours, and nothing about how a broken main line is caught or fixed changed.
- **Nothing needs you now.**

## Twenty-two waiting steps fixed before they start, and two new steps (plan change, D-3155, November 12)

- **What changed.** A ninth read-only check of queued steps (mostly owner-portal, help, backup and website steps) found plans a worker could not have finished as written; they were corrected before any started. Two small steps were added: T409 lets the automatic door check sign in as you the real way, so your owner pages can be checked at all, and T410 puts the "Get help" link on the business pages.
- **Calls made for you, all reversible (put to a Fable agent under your Nov 11 standing rule):**
  - The monthly report's "quotes that said the business needed more information" counts a quote whose "confirm on site" box is ticked or that is a paid diagnostic visit. Nothing reads the business's free-text notes. If you would rather have an explicit "I need more information" choice on the quote form, that is a small later addition.
  - The "Get help" link shows only on pages a signed-in business sees, never on homeowner pages, your owner pages or the public site, and not on the business sign-in and sign-up pages (the form needs the business signed in).
- **Also decided:** the five-year consent clock counts a number's last text either way, so the app now notes which number each incoming text came from; your owner settings page gets a box to record "stop texting this number" requests you receive another way (phone call, in person), as the consent rules require; the "Call from the Ask Hava number" button queues the call for the background worker, which holds the phone settings.
- **Nothing needs you now.**

## The test machines keep their saved builds again (D-3143, November 12)

- **What happened.** GitHub keeps 10 GB of saved builds for the project. The runner saved about 7 GB more after every merge, which pushed out the builds the checks reuse, so every check run since last night built from scratch (0 of 36 reuses hit today).
- **What changed.** The runner now keeps just one copy of each of its two saved builds, stops saving the part of one that its other build already holds, and saves only from the main line. The browser download the page tests use is saved the same way. Nothing about what is tested changed.
- **Expected.** The check runs reuse their builds again, which saves several minutes per run (about 7 on the longest job).

## Nine more waiting steps fixed before they start, and two new steps (plan change, D-3134, November 12)

- **What happened.** A seventh check of steps still waiting in line found nine that would have stopped partway: some would have broken older tests they may not touch, the Stripe stand-in step could not add the pages it was asked to serve, the won-dispute step relied on a Stripe read nobody builds, the charge-ID step only wrote the ID on a path that usually runs second, and two needs had no storage at all.
- **What changed.** Each step's instructions now name the right files and an approach that leaves every older test as it is. Two new steps fill the storage gaps. T406 stores the quote facts a business fills in on the quote form (trip fee, parts, permit, "price may change", Spanish), so every quote card can show them as the rules require and "Same as last time" can pre-fill them; until then nothing kept those answers. T407 stores the owner-portal "safety voice call" switch with the attorney approval date and reference, and adds the switch to your settings page.
- **Decided for you.** The safety voice call stays off at launch, exactly as before: T407 only builds the place to turn it on later, and it refuses unless every CALL-022 safeguard is built and tested, you have entered the attorney's approval, and you have just re-entered your second factor. The consent text's call sentence appears only while the switch is on. A quote stored before T406 (or a text quote confirmed without facts) shows in the list without a card rather than with made-up facts.
- **Nothing needs you now.**

## Seventeen more waiting steps fixed before they start, and one new step (plan change, D-3144, November 12)

- **What changed.** A read-only check of the queued website, alert and safety tasks found plans a worker could not have finished as written; they were corrected before any started. One small task was added: T408 makes a release (the homeowner's details going to the business) wait while safe mode is on and go ahead once it ends, if the job is still waiting for it.
- **Calls made for you, all reversible:**
  - The "Texting is temporarily unavailable" banner shows on the askhava.com pages (home, help, terms and so on), not inside the quote page or the business portal. WEB-007 says "the site has a status banner"; showing it on the portal pages too would need every portal page changed.
  - Old directory links: `/categories` and `/events` (the only old addresses the project files record) show the Ask Hava home page. Any other old address (for example a single listing's page) shows the normal "not found" page, although the rule says old directory addresses show an Ask Hava page. Google Search Console (still verified) lists the old addresses that still get visits; send any that matter and they can be added.
  - `askhava.com/terms` shows the homeowner terms and then the business terms on one page, each with its own heading.
  - The record of published legal versions starts empty and gets its first entries when you give the go to publish the terms and privacy policy.
  - The uptime check (`/healthz`) treats the background worker as down only when work has waited more than 10 minutes, so a quiet worker is not reported as an outage.
- **Nothing needs you now.**

## Nine more waiting steps fixed before they start, and one new step (plan change, D-3118, November 12)

- **What happened.** A sixth check of steps still waiting in line found nine that would have stopped partway, mostly because their change would have broken an older test they may not touch, or because they named code that does not exist where they said. One more older test (the emailed pick code) also needed its job's facts once the fee reads them.
- **What changed.** Each step's instructions now name the right files and an approach that leaves every older test as it is: the fraud-warning fix keeps honouring "already released" from its caller; the radius-matching, package-pick and opt-out-follow-up steps add new entry points beside the old ones instead of changing them; the call-status step also makes the masked call ask for its status reports, as a reviewed harness change. No rule for homeowners or businesses changes.
- **Decided for you.** Nothing recorded whether a business's card payment passed the bank's 3-D Secure check, which the dispute rule uses. Under your standing rule for owner decisions this went to a Fable agent, which chose to record it: a new step, T405, reads each charged pick's 3-D Secure result from Stripe and stores it before the dispute step (T314) is built, so a disputed charge whose job was released and whose payment passed 3-D Secure can be sent to the bank automatically at launch, as the rule says. A result that is missing or unknown counts as not passed, so that dispute waits for you.
- **Nothing needs you now.**

## A phone a team member adds now waits for your OK (plan change, D-3081, November 11)

- **What happened.** The rules say a phone that someone on a business's team adds (not the owner) should work only after the owner approves it. Checking the code found that it works the moment it is added: it can call homeowners and text as the business before the owner says yes. A team member could also change an approved phone to a new number that worked at once. This was listed last time as an open security item (IC-95) with no step assigned.
- **What changed.** Four new steps. T396 keeps such a phone switched off until the owner approves it, and a team member changing a phone's number switches it off again until the owner approves the new number; only the owner can approve, not even a team member with every permission. T398 makes the call and text handling check the approval again, keeps job-card and other notice texts away from a phone that is still waiting (that person gets the email instead), and emails you again whenever a team member changes a phone's number. Your approval is tied to the exact number you were shown, so if the number changes after you open the page or the email, the old approval button does nothing and you get a fresh email. T397 gives the owner a page listing waiting phones, showing who added each one and its last 4 digits, with Approve and Don't approve buttons. T399 makes the Approve link in the owner's email actually approve. Both need the owner signed in with a fresh code, like other account changes. Don't approve removes the phone. Two older tests that expected the phone to work at once now approve it first. Eight later steps had their database file numbers moved up by one again.
- **For later.** The rules also let the owner approve by replying YES to a text. No owner text about a new phone is sent yet (only the email), so that path waits for its own step and wording from you; until then the phone simply waits for the email or page. A link to the waiting-phones page from the portal home page is also left for later.
- **Nothing needs you now.**

## Nine more waiting steps fixed before they start, and one small new step (plan change, D-3112, November 12)

- **What happened.** A fifth check of steps still waiting in line found five that would have stopped partway: the safety-call step would have had to change older tests it was not allowed to touch; the step that adds job facts to older pick tests missed eight test files; the business welcome-email step put its code where the module rules forbid it; the business event emails needed an Approve link they could not make; and the "Why was I charged?" page could never pass the security door test, because no test business had ever been charged. Three more steps pointed at old line numbers or at a locked section of the architecture notes.
- **What changed.** Each step's instructions now name the right place and files: the safety-call step may make signature-only edits to three older tests; the job-facts step covers fourteen files; the welcome and event emails live in the businesses module and get their links and phone digits through the app's assembly code. A new small step, T404, gives each test business in the door test a charged pick (fake payments only) so the "Why was I charged?" page can be checked. No rule for homeowners or businesses changes, and no test is loosened.
- **Nothing needs you.**

## The catalog is stored when the app starts, and the Confirm step is fixed before it starts (plan change, D-3100, November 12)

- **What happened.** The open item from D-3094 was real: nothing stores the catalog in the database when the app starts, so on a fresh deployment every category would read as switched off. Separately, the waiting step that serves the business's Confirm and pay page (T261) named an old form of one payment call and a type that does not exist, was planned to load slightly more than the allowed share of the AI's working memory, and would have broken an older browser test of the bank-approval step that it was told to leave alone.
- **What changed.** A new small step, T400, stores the catalog each time the web app starts; it never switches a category on, so your on/off switches survive every restart. Every part of the app now follows one rule: your stored switch wins, and a category with no stored switch is off. The capability-checklist step (T368) follows that rule instead of falling back to the catalog file, and only adds one setup line to an older test. T261 now names the right call and type, updates one line of the architecture notes instead of loading a whole section (29% of the working memory instead of 46%), and may update that one older browser case so it checks the new "Checking with your bank" line too. No test is loosened.
- **Closes** the open item listed under D-3094 below.
- **Nothing needs you.**

## Six more waiting steps fixed before they start (plan change, D-3094, November 11)

- **What happened.** A third check of steps still waiting in line found six that would have stopped partway or misled the worker: new homeowner emails that an older test would reject, a category switch that would have broken an older license-change test, a test case that already passes today and so proves nothing, and three steps told to use code they cannot reach.
- **What changed.** Each step's instructions now name the right file or case: the opt-out emails step (T360) reuses the existing opt-out confirmation email and builds its one new email in code, as the check-in email does, so no older test is touched; a category never stored falls back to the catalog file's on/off setting, while a switch you make always wins. No rule for homeowners or businesses changes and no test is loosened.
- **Open item for the next plan change (now owned by T400, D-3100).** Nothing loads the catalog into the database when the app starts, so on a fresh deployment the stored category switches are empty and the text intake treats every category as switched off, while the sign-up checklist would fall back to the catalog file. The fix (load the catalog at start-up) is left for a follow-up step.
- **Nothing needs you.**

## Gate C now waits on proof, not just a date (plan change, D-3080, November 11)

- **What happened.** An outside 80-point review said the build is not yet ready for real customers, real texts or real charges. Checked against the files, the main gaps were real: the go-live step had a one-line description, your security checklist items had no place to be proved before go-live, nobody owned showing each business's name and license on the quote page, and nobody owned the AI-written questions and job cards.
- **What changed.** Go-live now opens only when a check finds your 14 must-do security items recorded, no open money, privacy or security handoffs, a clean check that no vendor kept customer details it shouldn't, a restore drill that met the recovery targets you set, a release record you signed and a fresh readiness verdict. Your "go live" counts only after a real alert has reached your phone in the rehearsal; if you say it too early, it is kept but doesn't count, and you say "go live" again once everything is in. You send each proof (a must-do item done, the test alert's date and ID, your release sign-off) as a reply on the owner issue, and a plan-change session writes it down; writing it down never goes live for you. If the vendor check finds a leak, a new step re-runs that check after the fix, and go-live waits for it to come back clean. You still do every step yourself. Four new steps build this (the check, the vendor check, the quote-page cards and the AI-written text), and the restore drill and handover pack now record the timings and the release record.
- **What you need to do.** Nothing now. Before go-live you'll see a list of anything still missing, including the recovery targets (how long a restore may take and how much recent data you could lose) only you can set.

## Linking a team phone by text gets an owner, and two waiting steps are trimmed (plan change, D-3079, November 11)

- **What happened.** The outside review you shared found one security item with no step assigned: when someone on a business's team calls a homeowner's line from a phone the business has not added, nothing yet sends the business the "Reply LINK <PIN> to add this phone" message, and nothing handles that reply. The build cannot finish its current stage while that item has no owner. The review also found that two waiting steps were planned to load more than the allowed share of the AI's working memory.
- **What changed.** Two new steps. T390 sends that message after such a call reaches the homeowner with the job PIN. T391, which follows it, adds the phone only when the reply comes from the business's main phone with the right PIN for one of its own open jobs, and only within 24 hours of the call. (They were one step; the independent review found it too big for one go, so it was split in two.) A wrong, reused or other business's PIN, or a reply 24 hours or more after the call, changes nothing, and after 3 wrong tries in a day that phone's LINK replies are ignored until the next day. The added phone's number is never stored, only a scrambled fingerprint of it, as for every linked phone today. Eight later steps had their database file numbers moved up by one to make room. The two oversized steps now update one line of the architecture notes instead of loading a whole section of it, and 26 other waiting steps had their memory figures re-measured.
- **For later.** A short "This phone is now linked" text after a successful LINK would need new wording from you, so none is sent yet. Also found while checking: a phone added by a team member (not the owner) works for calls right away, though the rule says it should wait for the owner's Approve. It is now listed as an open security item (IC-95) with no step assigned yet; the next plan change will give it one.

## Six more waiting steps fixed before they start (plan change, D-3083, November 11)

- **What happened.** A second check of steps still waiting in line found six that would have stopped partway or misled the worker: older tests the step did not own, a check order that would trip an older test, a missing setting that would have crashed a test in development, and stale line numbers. Two of them had already stopped for this reason: T345 (pinning the GitHub Actions versions) and T317 (the limit on new requests by text); both go back in line once this change lands.
- **What changed.** Each step now owns the few extra files it must touch, with strict limits on what it may change in them (only how a test builds its setup, or only the version text in a comparison), and its instructions name the exact code to use. No rule for homeowners or businesses changes and no test is loosened.
- **Nothing needs you.**

## The runner's start-up smoke test runs less often, with every red-build guard kept (harness and plan change, D-3058, November 11)

- **Who decided.** You told the overseer to let Fable make the decisions meant for you; Fable chose this one.
- **What happened.** Between noon and 19:29Z today the runner spent 228 minutes on its start-up smoke test against 690 minutes of real work: 29 runs on 18 versions of the code (11 repeats of a version already tested, about 95 minutes), and 9 of 23 sessions stopped to wait for a smoke before they could start a task.
- **What changed.** (1) When the only changes since the last real green smoke are up to 3 finished tasks, each already merged with all three required checks green, that smoke now stands for the newer code too. A real smoke still runs at least every 4 merges and at least every 6 hours, and any other kind of change in between (a plan or harness change), any failed smoke, failed nightly run or failed check on any of those versions, or anything the runner cannot read, makes it smoke again. The number is one setting in `kit/runner.json`; 0 turns it off. (2) When one lane is still smoking a version another lane has already smoked green, it stops its own unfinished run and uses that result. A finished result of its own, pass or fail, is always used.
- **What is protected.** None of this ever applies while the build is marked broken; clearing a broken build still needs a brand-new green smoke; a failed smoke still marks the build broken and queues the fix exactly as before.
- **Nothing needs you.**

## The build no longer pauses for a five-hour limit (plan change, D-3056, November 11)

- **What happened.** The pacer also budgeted a five-hour token window, using a made-up 30M figure. By 19:10Z that figure was nearly used up, so it would have let only about four tasks run at once until 20:04Z, while the week still had tokens to spare.
- **What changed.** You said you don't have a five-hour window, so the pacer now ignores it and only watches the week. If a real usage reading ever says some limit is at 100%, the build still stops until that limit resets; it never pays per use.

## A runner self-check no longer trips on work in progress (harness change, D-3057, November 11)

- **What happened.** One of the runner's own checks before claiming a task compared the plan with the build's live progress and failed whenever a task already being worked sat at the head of the longest remaining chain. The build itself was fine, but the runner stopped without claiming anything five times today, and enough of these in a row could have wrongly marked the build broken and undone good work.
- **What changed.** The check now only considers tasks the runner could actually pick up, so work already in progress no longer counts against it. It still catches the mistake it was written for, and a new test reproduces today's failure.

## Five waiting steps fixed before they start (plan change, D-3055, November 11)

- **What happened.** A check of five steps still waiting in line found that each would have stopped partway, because the plan asked for something the code or older tests do not allow.
- **What changed.** The business's Confirm page step is split in two: one part records the business's agreement to the terms on the Confirm page and adds the extra code check for a shared inbox; a new step, T388, emails the homeowner a copy of the quote she accepted and shows it on her quote page. The business sign-in step may now change a few lines in an older test (only how it builds the app's router) so the new pages can be checked. Quiet hours for waiting texts are checked by the new text sender itself, so older tests stay as they are. The pest-license step keeps what it can do, and a new step, T389, pauses a pest business's pest jobs when a homeowner reports its license is wrong. The nightly payments check reads Stripe in pages through a new read, so older tests stay as they are.
- **Still open.** Nothing yet lets a homeowner send the wrong-license report (no page or text keyword for it). And the pest quote card's line "This business told us it holds … license" is not built by any step. Both go in the next plan change.
- **Nothing needs you.**

## A flaky coverage check on the payments code gets a fix, first in line (plan change, D-3049, November 11)

- **What happened.** The build requires at least 95% of the payments code's branches to be exercised by tests. After the last refund change it sits right on that line: the same code measured 95.07% on one run and 94.94% on another, so one test reaches a piece of payments code only some of the time, and the check now passes or fails by chance.
- **What changed.** A new step, T387, finds that piece, makes the test reach it every time, and adds refund tests so payments has room above 95% (at least 95.5%). It only adds or fixes tests: no payments code changes, the 95% bar stays, and no existing check is loosened. It is the next step the build picks up.
- **Nothing needs you.**

## The build now works five tasks at once (plan change, D-3043, November 11)

- **What changed.** You said not to worry about the token budget, just to use the tokens efficiently. The runner now works up to five tasks side by side instead of four.
- **What can still slow it.** The five-hour and weekly usage limits still apply: when a window is nearly used up, the pacer holds the next task back, so five lanes may run as four or fewer. Each task still runs once, on its planned model.
- **Safety net.** Two tasks side by side still never touch the same files or sit in different stages. If one extra lane fails twice in a row for a harness reason, the runner drops to one lane by itself and tells you why; the overseer reads the reasons before turning the lanes back on.
- **GitHub's limit.** GitHub runs about 20 build jobs at a time, and one task's hand-in starts about eight. When several tasks hand in together, the extra jobs wait their turn; nothing is cancelled or failed, they just take a few minutes longer.
- **Undo.** Setting the lane count back to 4 is a one-line logged change.

## Your call: a try lost to an outside outage is given back; T332 gets its try (plan change, D-3031, November 11)

- **What happened.** T332's third and last try was failed by the Ubuntu download outage (D-3030): the step that sets up the test browser could not download, so its accessibility and journey tests never ran. The rules only gave a task an extra try when the plan itself was wrong, so you were asked, and you said "Give it back".
- **What changed.** The build rules now say: when a try fails only at a setup step, before any of its tests ran, because of an outside fault that a logged fix has since removed, the task gets one more try, on Opus. A failure inside a test, or in the task's own work, never counts. T332's plan now carries the note that lets the runner give it that try; its work and tests are unchanged. T384 and T269 lost a try the same way but still have tries left.
- **Nothing needs you.**

## The share box at the pick is required, and five older tests tick it (plan change, D-3032, November 11)

- **What happened.** The step that adds the homeowner's "Share my first name and the job address" box at the pick stopped a second time. Pressing Pick without ticking the box must now show an error and pick nothing, but five older tests press Pick without the box, and that step was not allowed to change them.
- **What changed.** The same step may now change those five tests, and only to tick the box before pressing Pick; every check they make stays the same. Because it now changes finished tests, it runs as a harness step with the stricter review. One queued step that also edits one of those tests now waits for it.
- **Also pinned.** The tick is saved in its own small record and attached to the pick only once the homeowner's code checks out. If she forgets the box, the page says so at the top, takes her to the box, and keeps the backup quote she had chosen. The box's Spanish wording is left to that step, which logs it.
- **Nothing needs you.**

## Browser setup survives an Ubuntu mirror outage (harness change, D-3030, November 11)

- **What happened.** From about 13:48Z the build servers could not reach Ubuntu's download mirrors. The step that prepares the test browser waited 12 minutes for some optional fonts and then failed, so the accessibility and journey tests never ran and T384 lost an attempt.
- **What changed.** The step now waits less, tries three times, and if the mirrors stay down it carries on with what the server already has, but only after proving the browser starts and shows a page. If it cannot, the step fails as before. When it carries on, the run shows a warning.
- **What is not changed.** No test, rule or check is relaxed. Only optional fonts for languages the site does not use (Chinese, Japanese, Thai and the like) can be missing.
- **Nothing needs you.**

## A license list change updates a business's job types (T207, D-2592, D-2595, D-2596, November 10)

- **What it does.** When the state's daily license list changes a business's classes, the job types the old license covered and the new one no longer does come off at once, with an email saying which and why; job types the new license adds are offered by email and never ticked for them. Pest control, septic pumping and home inspection (licensed by another agency, not by a class) and the no-license trades are never touched by a class change (D-2595). A retry of the same day's list never sends a second email (D-2596).
- **Your call: when to pause (D-2592).** "A removed class that leaves no covered job type pauses the business" is read as "nothing left on its list at all". A plumber whose license lapses but who also ticked window cleaning keeps getting window-cleaning cards and is not paused. If you meant "paused whenever no licensed job type is left", say so and it changes in one line.
- **Your call: the way back.** A business paused this way has no way back yet: it is not resumed when a later list shows the class again, and it cannot resume itself. For now only you could resume it, once a page for that exists. A later task should add the resume; tell us if it should be automatic when the license comes back.
- **One known gap.** The Spanish email names the job types by their English catalog names; the sender's task needs Spanish job-type names (BIZ-018).
- **Not wired yet (D-2593).** The daily list import does not call this yet and no sender delivers the email.
## The homeowner calls contact card (T199, D-2409 to D-2413, November 10)

- **Copy fixed (D-7645, December 23, 2026).** The welcome email's third line said "Save the attached contact card", but the card is a link, not an attachment. It now says "Save the contact card linked at the end of this email".

## Handyman split jobs: your ruling (plan change, D-2407 and D-2408, November 10)

- **Your call, as you put it:** "I only care about individual jobs being under the 1000 mark" and "I dont want the 30 day rule". The 30-day split-job check is gone. Each handyman job is judged only by its own price: under $1,000 is fine, $1,000 or more is refused. Another job by the same handyman at the same house never blocks a quote. Task T347 removes the old check and its tests.
- **Kept:** the handyman still ticks the box saying the quote is the full-job price under $1,000 with no permit, every handyman card still says "Not a licensed contractor", and gas, smoke-alarm, sprinkler and permit jobs still never go to a handyman.
- **Legal note (recorded as your informed choice):** Arizona's handyman exemption is strict about splitting one project to stay under $1,000, and a word with your lawyer was suggested before launch. You decided to drop the check anyway. The handyman's own promise not to split a project (in the pilot terms) stays.

## The security assessment (plan change, D-2346 to D-2350, November 10)

- **What it found.** Four points, all confirmed in the code. (1) Fifteen places in the build automation load outside tools by a version label that their authors can move, including the step that runs Claude with the build's access; they will be locked to exact versions, and a test will keep every workflow locked. (2) and (4) Two sign-in steps for businesses could be hurried past the five-try limit or hold the database while waiting for the texting service; those fixes were already planned or are added to the same task. (3) A texted code for one thing (for example signing in) could also confirm a different thing, such as deleting a homeowner's data. Each code will now work only for what it was sent for, with at most five tries.
- **Choice made for you:** no separate Twilio Verify service just for delete confirmations. The app-side check closes the gap without a new Twilio setup step. If you ever want that extra separation anyway, it is an option you can choose later.
- **Not done yet, on purpose:** the build robot's job still has wide write access and the push key. Narrowing that changes what the robot can do, so it needs its own trial run; it is noted as a risk for a later change.
- **Its 38 test cases** are saved for the war games, which must run each one or say why not, only in the test setup with made-up accounts.
- **Nothing needs you.**

## The seventh outside review (plan change, D-2329 to D-2335, November 10)

- **One question for you (handyman split jobs; answered November 10: no split-job rule, D-2407).** Today a handyman's quote is blocked when the same business has another handyman job at the same address within 30 days and the two together reach $1,000 or share a job type. It checks pairs, so three $400 jobs of different types at one address in 30 days pass ($1,200 in all, but each pair is $800). Should the check add up all of that business's handyman jobs at the address in the window? Nothing changes until you answer.
- **What it found and what changed.**
  - **Fee-free inspections would have been charged.** The app didn't yet store what kind of job each request is, so a buyer or refinance inspection would have carried a fee. Each job now stores its category and job type, and the fee is worked out from them. Nothing charged in the meantime: the Confirm page isn't live and now waits for this.
  - **Choice made for you:** when intake couldn't settle the exact job type and one of the possible types is fee-free, the job is treated as fee-free. It's never charged when it might be a sale-related inspection.
  - **Emergencies (the overseer's call).** An emergency job's cards go out before the detail questions, so at that moment the app knows the trade but maybe not the exact job type. It saves what it knows, then narrows it as the homeowner answers; it can only narrow, never switch to a different trade. When she picks a business, the fee uses the latest saved answer, with the same fee-free rule as above. If the job type was somehow never saved, the pick still goes through (nobody is turned away in an emergency) at the normal one-time fee for the quote's size, and you get a High alert to check that fee before the business confirms. Outside emergencies, a pick with no saved job type is stopped instead.
  - **Package (tier) quotes and per-visit prices can now be picked.** The homeowner picks a package on the quote page, and a per-visit price must state how often visits happen (weekly, every two weeks and so on); for any other schedule, such as twice a week, the business enters the monthly amount instead. A homeowner who texts "2 YES" for a package quote is sent the quote-page link to choose the package; whether texts should name a package is your call.
  - **Phone numbers split over several lines** in a business's quote are now caught.
  - **The daily code-send cap** now holds when many people ask at once.
- **Nothing else needs you.**

## The sixth outside review (plan change, D-2301 to D-2307, November 10)

- **What it found.** Three of its eight points were already handled by the fifth review's tasks. The new ones: a free ($0) pick's release check didn't confirm that the free decision belonged to that same pick, so one free decision could have waived the fee on another job of the same business; a refund was booked as the whole charge without checking what Stripe actually refunded; the nightly money check only looked back 7 days and read everything at once; the rate-limit counters (which hold visitors' internet addresses) were never cleaned up; and a text that failed to process was only alerted, never retried.
- **What changed.** Five new tasks (T333 to T337) plus additions to T261, T255, T319 and T328. Choices made for you:
  - **Only full refunds.** Ask Hava only ever refunds a whole charge. If Stripe ever reports a smaller refund, the books record what Stripe says and you get an alert; if it reports another currency, the books keep the charge amount and you get an alert to check it.
  - **Money-check catch-up.** If the nightly check was down, it catches up from its last good run, however long ago, reading page by page so nothing is skipped. If it was down more than 2 days, you also get an alert so you know.
  - **Text retry (the overseer's call, made under your "final say").** A text that failed to process is tried again up to 3 times. Each try reads the text back from Twilio, which keeps it until day 31. The app never stores the text itself; after day 31 the retry stops. A STOP or HELP is always honoured; if she has texted again since, only the STOP or HELP part is done; any reply waits for daytime hours.
  - **Rate-limit cleanup.** Old counters are deleted daily, so visitors' addresses aren't kept longer than a few days.
- **Nothing needs you.**

## The fifth outside code review (plan change, D-2284 to D-2289, November 9)

- **What it found.** Seventeen of its twenty points repeat the fourth review and already have tasks. Three are new. The biggest: several background jobs the app queues have no worker set up to run them, mostly payment ones (checking a charge that hasn't answered, the timers, refund retries, the nightly money check) plus some business emails, the charge receipt and the safety call. Today they would just pile up unrun. The other two: a Stripe "payment succeeded" message with a missing job reference, and a fraud warning that arrives before its charge record, were each being dropped without telling you.
- **What changed.** Five new tasks (T327 to T331): a check that fails the build whenever a queued job type has no worker and no named owner, plus a High alert if one ever gets stuck; one task each for the payment jobs, the business emails and the remaining three event types; and one for the two Stripe cases, which now record the message and alert you. The Confirm page (T261) now waits for the payment jobs. Two of these tasks touch money and get an extra independent review when built.
- **The review's verdict.** It says "not approved for production or real customer and money traffic". That matches the plan: nothing goes live before Gate C, your own go.
- **Nothing needs you.**

## Your Fable week: everything switches to Fable at Thursday's reset (harness change, D-2225, November 9)

- **What you asked.** "on Thursday when the usage resets, I want to switch everything to fable and run the usage all the way through so I can use one of my fable resets to bring usage back to zero", then "Back to opus. Its just to get more tokens out of the week for the build series."
- **What happens.** At the weekly reset (Thursday, November 12, 17:00 UTC, 10 a.m. Phoenix) the build switches itself to Fable: every worker, every reviewer and the runner's own session. The task list is not changed; the switch is one setting the runner reads. It also stops holding back at about 97% of the week and keeps working until the plan's real limit is reached; then it waits, as it always does, and never pays per use.
- **Back to Opus by itself.** The first time the week's usage runs out while on Fable, the switch turns itself off and a note says so. From then on every task runs on its usual model (Opus) at the usual pace, with nobody changing anything.
- **A task the limit interrupts** is simply retried after the reset; it does not count as a failed try.
- **After you use your reset.** The build waits while the old "100% used" reading stands, and carries on by itself, on Opus, as soon as a fresh reading shows the usage back down (within a few hours at most; sooner when a run starts).
- **Ending it early.** One date in that setting ("until") also ends the switch; the overseer does it through a normal reviewed change if you ask.
- **If Fable is not accepted.** If the build's tools refuse the Fable model name, that task simply runs on its own model instead, costs no retry, and a note says so; the rest of the week then stays on the usual models. The exact model name the build tools accept could not be tested ahead of Thursday from here, which is why there is a fallback.
- **Nothing needs you.**

## The fourth outside code review (plan change, D-2200 to D-2209, November 9)

- **Answered (F26).** The "business hours" clock used for business deadlines (for example the 4 business hours a business has to confirm) runs 8 a.m. to 8 p.m. every day, weekends included, as D-004 and JOB-007 say; the reviewer asked whether weekends should count. You answered in chat: "Yes keep weekends", given in chat to the overseer, outside the owner-issue inbox; recorded here as his answer, no rule change (D-2200).
- **What changed.** Fifteen new tasks (T311 to T325) and additions to fourteen queued ones. The important ones: a phone call to a masked number could, in a rare timing, connect a business to the wrong homeowner after the read-back; it will connect only the job that was read back (T311). Night EMERGENCY job emails were being held until 8 a.m. and lost their EMERGENCY subject, and nothing was sending business notices yet; both fixed (T313). A bank dispute's paperwork or its $15 fee could be lost if the system stopped at the wrong moment, and nothing was sending dispute paperwork automatically; both fixed, with a button for when you send it yourself in Stripe (T314, T205, T304). A homeowner's feedback words were kept after "Delete my data" and after 3 years; they will be blanked (T315). The rate limits on sign-in, codes, quotes and new requests were built but not switched on at any page; each page's task now switches its limit on (T317 and others). Failed incoming texts, refused webhooks and alerts will now reach you instead of only a log line, and the same alert won't repeat while it's open (T325, T204, T319, T320). A lower-case street name like "smoketree" no longer triggers the 911 safety text (T312).
- **Calls Claude made that you may want to check.**
  - **Business names in texts (T316).** No part of the app stored a business's public name, so the LIST reply named no one and the "who's calling" text could not be sent. The name will come from the business's license record (its trade name or DBA if it has one, otherwise the business name), screened for phone numbers and links. Businesses can't edit it themselves yet.
  - **The 5-year phone and opt-out records (T321).** Your privacy policy says these are kept 5 years after the last message. They will now be deleted at 5 years, except for a number that texted STOP: it keeps its opt-out record and its locked phone number, because the system needs the number to keep recognising the opt-out after its security keys are rotated; deleting it would mean that person could be texted again. Whether the privacy policy should say that opted-out numbers are kept longer is your call.
  - **Coverage floors (T324).** Money and privacy files outside the three already-floored parts get a 95% test-coverage floor where they already meet it; any that measure lower get their measured level for now and will be listed here by name.
- **Still open.** The quote page's cards don't yet show each business's name, license lines and review links (PICK-041); no task owns that yet, and the overseer will name one.
- **Nothing else needs you.**

## Built pages nobody was putting on the site (plan change, D-2128, November 9)

- **What changed.** Several finished pages had no task putting them on the site: business sign-up, the links in business emails (including the quote form), complaints, "Why was I charged?", the emergency-email switch, the homeowner portal and "Download my data", your own sign-in and owner pages, and the quote page's close button. Ten new tasks (T301 to T310) serve them, two in stage 4 because the business journey needs them, eight in stage 5; the homeowner check-in answer page is now served by the task that builds it (T231). Nothing needs you.

## Fourteen finished hand-offs closed in the register (plan change, D-2116, November 9)

- **What changed.** The register of hand-offs between parts of the system (`docs/integration-closure.md`) had fourteen security, money and privacy rows whose tasks had all finished but were still marked open, which would have stopped stage 4 from finishing. Each was checked against the merged code and its tests, and all fourteen are now closed with the merge and the tests that prove them: first texts racing, a business phone's STOP, names kept out of what the AI would see, refunds, Stripe's events, paid and free picks releasing their details, the business seeing them again, the masked line's retry, the card-confirm flow against the pretend Stripe, call PINs, a changed public record, the coverage floor, the register check itself, and business texts asking for consent at send time.
- **One gap reported to the overseer.** No task yet puts the business portal's pages on the live site (the released job's page, the portal home, notice settings). The code behind them is built and tested, but a business can't open them in a browser until a task serves them; the business journey test (T099) will need it. The overseer will name the task.
- **Gap closed (D-2117).** The business portal had no task serving it; a new task, T300, now does (home, a released job's page, billing and statements, notice settings), and the business journey test waits for it. No effect on dates beyond one more task.
- **Nothing needs you.**

## Connecting the app to the AI (D-2065, November 8)

- **The gap.** The last change found that nothing in the plan connects the app to the AI: there is no setting for where the AI lives or for its key, the app never builds its AI connection, and nothing calls the AI when a homeowner texts or chats. As planned, the app you'd get would never use the AI, and the war games would never test it.
- **What's added.** Two new tasks, because the order of the plan needs two. T298 adds the settings and the real Claude connection: in development and testing it talks only to the pretend AI on the same machine, the real Claude address is the only other one it accepts, the key comes only from the host's secret settings and never shows up in a log or error, and no real key works outside the test site and the live site. If the live site starts without its AI key, it still starts, with the AI off (Hava asks the fixed questions) and a high alert naming the missing setting, so a launch with the AI off works at Gate C; the Gate C key checklist now lists the AI key. It comes before the real-AI test on the test site (T137) and the pre-war-games review. T299 builds the connection once when the app starts and calls the AI from texts and web chat: an incoming text is saved first, nothing holds the database while waiting on the AI, no AI call happens before the consent text, the area check or (on web chat) the phone code, and if the AI is off, too slow (3 seconds), over its limits or failing, Hava asks the fixed question at once. It comes after the AI-limits task (T236) and before the first war-games round, so every round runs with the AI connected.
- **What the review checks.** The pre-war-games review now confirms T298 is done and T299 is still lined up before round 1; anything missing comes to you as a must-fix item.
- **Still open, worth a look.** The AI-written words (rewording a question, the follow-up, the job card and the project file) were planned for earlier tasks that couldn't build them, and they still have no task. They only matter while "AI on scrubbed text" is switched on; with it off, Hava uses the fixed questions and the homeowner's own words on the card. Until a task builds them, with the AI on Hava still can't reword or skip a bank question, ask the AI follow-up, or have the AI write the job card or the project file (so the content check those words would pass through never runs on AI text either). That means the war games will test the AI reading a request but not any AI-written words. They're listed as an open item (IC-53), and the pre-war-games review must rate it for your war-games go, so you can decide then whether to build them first.
- **What doesn't change.** Fees, privacy, consent and wording are untouched, and no requirement changed.

## Your AI-capacity and national-scale review (D-2054, November 8)

- **Already in the plan.** The main risks it raised are covered by the last change: nothing holds the database while waiting on the AI, the AI limits per message are reserved in one step, and a homeowner waits at most 3 seconds before Hava asks the fixed question (T236, T296). No duplicate tasks were added.
- **What's added.** The pre-war-games review (T242) now checks every outside service the app calls (texts, calls, codes, email, payments, letters, license lookups, file storage and the AI) for the same mistake, waiting on the service while holding the database, and lists each place with where it is in the code; any it finds come to you as must-fix candidates with the other P0 items. It also says whether the AI code leaves room for a later per-model limit and usage figures. The war-games scenario (now T1071, D-7709) adds a load test on fake data and stand-ins only, so it costs no AI money: at least 100 conversations at once, web chat and texts mixed, repeated webhooks, and a pretend AI that answers slowly or says "too busy" in bursts. Each round reports how many AI calls were running at once, how many were refused by the limits, how often Hava fell back to the fixed question, how long people waited (typical, slow and slowest cases), how busy the database and the background work got, and any duplicate text, or any AI call caused by the same text arriving twice, which must be zero. The last round says what slowed down first.
- **A gap found on the way.** Nothing in the plan yet connects the app to the AI: there is no setting for where the AI lives, the server never builds the AI connection, and the job of wiring the AI into the conversation (IC-23) has no task. The war games need it (the test site's real Claude calls and the load test's slow-AI part). The pre-war-games review must now check it, and if it's still missing it comes to you as a must-fix item before the war games. Until then the load test runs without the AI and says so.
- **Not done, and why.** More API keys don't add capacity: keys on one account share its limits. A second AI provider, or switching to one when Claude is slow, isn't planned: the plan uses Claude only, and adding another company that sees homeowners' words is your privacy and product call. If you want it, say so and it becomes a plan change.
- **Waiting for real numbers.** A shared limit on AI requests across all servers, an automatic cut-off when the AI keeps failing, cheaper models for simple steps, prompt caching and tests at 10,000 to 100,000 conversations wait until the war games (and later, real use) show they're needed.

## Your intake-speed review and your 3-second reply limit (D-2038, November 8)

- **What was checked.** The review you shared was checked against the code. One real risk: when the AI reading is wired in, the code as written would keep a database connection busy while it waits for the AI, up to 20 seconds per call by default (retries included), and the text-message webhook does its work inside one database transaction. A few slow AI answers at once could tie up the database for everyone.
- **What changes.** A new rule (AI-029): nothing holds the database while waiting on the AI, an incoming text is saved before any AI call, and the per-message AI limits are reserved in one step so a repeated webhook can't slip extra AI calls past them. T236 (AI-call budgets) builds and tests it; the task that later wires the AI into texts must keep it. The war-games harness (T234) now records how long each step takes (from a message to the next question, the AI's time and any database wait) as typical and slow-case figures per scenario, on fake data only. It also counts how many turns fell back because the AI was too slow.
- **Your reply-time decision.** As you said, 20 seconds was way too long. Any AI call a homeowner's reply waits on now gets 3 seconds by default; the setting can go from 1 to 5 seconds and never higher, and retries only happen inside that time. If the AI hasn't answered in time, Hava asks the fixed question at once. A new small task (T296) builds it before the pre-war-games review, so the review and the war games test it; the review recommends the final value between 1 and 5 seconds and the war games confirm it. Reading a business's quote, which no homeowner is waiting on, may keep a longer limit.
- **What doesn't.** Fees, privacy, consent and wording are untouched. The fixed question path and the AI call budgets the review suggested are already in the plan. Prefetching the next question and uploading photos early wait for your sandbox review; voice and prompt caching are not planned for now.

## The runner now wakes itself up (D-1451, November 2)

- **The problem.** The build only started its next step when something nudged it: a task finishing, or GitHub's hourly timer. That timer is unreliable: it went off 24 times in 123 hours, with gaps up to almost 8 hours, so a quiet build could sit for hours doing nothing, or wait for a session like this one to nudge it.
- **What happens now.** Every time the runner finishes a turn, it sets its own alarm: 20 minutes when there is work waiting, just after the current task's time runs out when one is in progress, or just after the usage limit resets when it is waiting on that. When the week reaches about 97%, it sleeps in steps of under 6 hours until the weekly reset and starts again by itself, so no one has to schedule the restart.
- **The safety.** Only one alarm exists at a time. When it goes off, it checks that nothing else is running and no task is in progress before it starts anything; the existing locks are unchanged. It never starts anything while the runner is switched off or while a broken `main` is waiting for a person. The hourly timer stays as a backup.
- **Cost.** None in money: the repository is public, so GitHub's build minutes are unlimited. The settings file that still described the old private-repository limit of 3,000 minutes now says that (the old figures are kept in case it ever goes private, when the sleeping alarm would cost minutes).
- **Also fixed.** One task's test failed because a leftover build from the runner's own check of `main` was reused with the wrong folder baked in. The runner now clears its own project's build pieces after that check (the downloaded libraries stay), so a task always builds its own copy. The price: every task now rebuilds the project's own code once at its start (the libraries it uses stay built), which adds some minutes to each task.
- **Follow-up for a later plan change.** Have the tests that look up files by their build-time folder (`env!("CARGO_MANIFEST_DIR")`, `fake_data` among them) find that folder while they run instead; then the clean-up above can be dropped and the rebuild cost goes away.
- **What you may notice.** In GitHub's Actions list, the runner's alarm shows up as many short runs marked cancelled or skipped: each new alarm cancels the one sleeping. That is expected and harmless.

## Two tasks finishing together no longer cost a try (D-891, October 31)

- **What happened.** On October 30 two tasks (T024 and T028) each lost one of their three tries only because another task merged into the same shared files just before them (a list of code libraries, the architecture notes, this file). The work itself was fine.
- **What the runner now does itself.** When both sides only added lines at the same spot in those shared files, the runner keeps both, the newer `main` lines first. Both of October 30's clashes would have been fixed this way with no one involved. Anything else, such as two edits to the same line, is never guessed.
- **What it hands back.** For any other clash, the task keeps its try. A worker merges `main` in, sorts out the clash keeping both sides, runs the tests, and the reviewer checks the result again before it is pushed. This can happen twice per try; a third clash, a failed test or a blocking review counts as a failed try, as before.
- **The rule that changed.** The build brief said a real clash "fails the attempt". That line (`BUILD_BRIEF.md:224`) now says the runner hands it to a worker on the same attempt first.

## Worth a look first: two tasks at once is ready, but still switched off (D-620, October 30)

- **What's new.** The runner can now work on two tasks at the same time, which should roughly double how fast the build moves. It stays off: `kit/runner.json` still says `"lanes": 1`. Turning it on means changing that one value to `"lanes": 2`, made separately once you've looked this over. That file is now part of the locked plan, so the same small change also refreshes the plan's fingerprint and adds a one-line decision entry saying why; that way the switch is always on record.
- **Safety rules when it's on.** Two tasks only run side by side when they don't touch the same files, are in the same stage, and everything they depend on is finished. A stage's cleanup task always runs alone. If `main` breaks, both lanes stop and only the fix runs. Usage pacing counts both tasks, so two at once can't overshoot your plan's limits.
- **Keeping pull requests current.** When one task merges, the other task's pull request falls behind `main` and GitHub won't merge it. Until now someone had to update it by hand. The runner now does it itself, with a normal merge, and only accepts the result if it's exactly the reviewed work plus `main`. If the two tasks really clash, it doesn't guess: that try fails and the next try starts from there. This also helps with one lane, whenever `main` moves under a waiting task.
- **If two at once misbehaves** (only failures that really come from running two at once count, not a task's own mistakes), the runner drops back to one task at a time after two such failures in a row, tells you why in an issue, and stays there until someone runs `python3 -m runner --restore-lanes`. It won't flip back and forth on its own.
- **The rule that changed.** The build brief said "one task per session, one session at a time" and "nothing new is claimed while any task is waiting to merge". Those lines (`BUILD_BRIEF.md:209`, `:210`, `:222`, `:224`) now allow up to `lanes` tasks at once under the rules above. The decision log quotes the old and new wording.

## A build rule changed so retries can push (D-583, October 30)

- **What happened.** T167's first try pushed its work. The second try started a brand-new branch from `main`, as the task's instructions said, so its push clashed with the first try's work. The runner never overwrites a branch, so the push was refused, and the runner wrongly said the push key was at fault and blocked the task.
- **The rule that changed.** The build brief said every task branch is "created from the latest `main`", and it also forbids overwriting a branch. On a retry both can't be true. The brief (`BUILD_BRIEF.md:246`) now says a retry carries on from its earlier branch with the latest `main` merged in, and starts clean on a new branch name (ending `-a2`, `-a3`, and so on) when that can't be done. This is the change most worth your second look; the decision log quotes the old and new lines.
- **How it works now.** Before each try, the runner prepares the branch itself. If the old pull request was set to merge on its own, the runner closes it first, with a note, so nothing unreviewed can slip in; it opens a fresh one after the review. If a merged pull request ever turns out not to be the reviewed one, the task is blocked for you to look at instead of being marked done. A refused push now says what really happened.
- **Unblocking.** A task blocked by something outside its own work (a refused push, a permission, a missing proof) goes back in line with `python3 -m runner --requeue T### --reason "..."`. It never adds tries beyond the usual three, and it waits while any task is running.

## Follow-up: unreviewed work can't sneak in, and nothing waits forever (D-584, October 30)

- **If a merge ever brings in work nobody reviewed**, the build now treats `main` as broken: it undoes that merge automatically, then puts the task back in line. STATUS.md shows it at the top. Before, the task just sat blocked. A merge that only brings the branch up to date with `main` (GitHub's "Update branch" button) is fine and isn't flagged.
- **If a try dies halfway**, the runner only picks up its pull request when it's exactly what was reviewed. Otherwise the task simply gets its next try. Before, it could pick up the wrong pull request, or wait forever on one it would never merge.
- **If someone pushes to a pull request after its review** while it's set to merge on its own, the runner closes that pull request first, so the unreviewed version can't merge, and the task gets another try.
- **Nothing for you to do**, unless the runner sends you a note that it couldn't check a merge after two hours of trying. That note says what to look at.

## Two loose ends from the task queue and rate limits (D-708 to D-710, October 30)

- **The visitor's address on Railway is a guess for now.** Rate limits count requests per visitor address. The app reads that address from a header Railway's front door sets, assumed to be `X-Real-IP`. Nobody has checked this on the test project yet. If it's wrong, every visitor shares one count and gets limited sooner. That's the safer way to be wrong, but it still needs fixing. It gets checked and written down in `docs/deploy.md` when the test project is set up (OPS-050). Nothing for you to do.
- **Old rate-limit counts aren't cleaned up yet.** The cleanup code exists, but nothing runs it yet. The task that adds the first nightly job will hook it up. Until then the old counts just take a little database space.
- **A stop or deploy doesn't use up a task's tries.** When the worker shuts down cleanly, any task it was still running goes back in line as if it never started. If a task was cut off halfway, it runs again from the start. Every task is built to be safe to run twice.

## How legal, tax and insurance items are handled now (October 28, 2026)

You've decided not to hire a lawyer, a CPA or an insurance broker for now, to rely on AI research instead, and to accept that risk yourself. So, throughout this file (D-367; D-7707 later added one paid lawyer's review before accounts are switched on or the pilot ends):

- **Every "ask a lawyer", "TCPA attorney", "CPA" or "trademark attorney" item** now reads "AI legal-research memo + your decision". The four memos are finished and are in `/home/claude/hhq/outputs/legal/` (Memo 1 contractor status and consumer law; Memo 2 messaging, privacy and data; Memo 3 business setup, tax and trademark; Memo 4, an attack review of the other three, which wins where they disagree). Older items below still say "(in progress)"; read that as "finished". They are research, not legal advice, and no lawyer checked them.
- **Fix round 12 (D-371 to D-388) put the memos' must-fix items into the spec.** What's left for you is in the fix round 12 section at the end of this file.
- **Insurance stays a recommended purchase.** It's cover for when something goes wrong, not advice. Memo 3 and Memo 4 lean to a tech E&O policy with cyber, bound before the first introduction. *(Oct 28: you chose to handle insurance after the business is fully working, D-426.)*
- **Government filings and registrations stay your actions:** the LLC, the Lake Havasu City business license, a TPT license if you choose that path, a trademark filing if you want one, and the Twilio and Stripe accounts.
- **Nothing in the spec got looser.** The homeowner safety voice call stays off: its switch still needs a recorded attorney approval (CALL-019), and now also Memo 2's six conditions built and tested first (CALL-022). If you want it on under your own recorded decision instead, ask for that as a spec change.

## Pre-build engineering audit (October 28, 2026, D-479 to D-483): three things only your hands can do

You asked for the decisions to be made on best practice rather than brought to you, so they were (D-483). The audit report is `docs/audit/prebuild-audit-2026-10-28.md`; the verdict is `docs/build-readiness.md` (**not ready to build yet**, on purpose). What is left is three settings only you can change, each sent as its own GitHub issue when the time comes:

1. **Give the build its own identity.** Run `claude setup-token` at a computer and paste the token into the repository secret `CLAUDE_CODE_OAUTH_TOKEN` (never into chat). The build then pushes and comments as the Claude app instead of as you, so a comment that says "approved to build" is provably yours. In the `protect-main` ruleset, turn on "Require review from Code Owners": only pull requests that change the rules themselves will wait for your tap.
2. **Four ruleset settings:** add `Governance` as a required check; set GitHub Actions as the source of all four checks; turn on "Require branches to be up to date"; add a ruleset on `claude/kit-state` that blocks deletion and force-pushes.
3. **One number:** the GitHub Actions minutes your plan includes (repository Settings, Billing). Reply with it so the schedule is paced to fit.

Decided for you: Sonnet writes by default and Opus writes the money, privacy, security and recovery code with Opus reviewing all of it; the live site only ever deploys a commit you name after an independent security review; at launch photos must be JPEG or PNG (phones send those by default), HELP notifications reach your inbox scrubbed, and a pick made by text never triggers an automatic charge.

**What the audit changed without you:** governance rules and an operating manual for every session; a fingerprint of the plan that fails the build if any plan file changes without a logged decision; progress counted in verified requirements instead of finished tasks; 28 new security and privacy requirements with their tests and owning tasks; two new harness tasks (the twin gate, which the `Twin` check never actually ran; the end-to-end journeys in CI, which no workflow ran); coverage floors moved ahead of the vault and licensing code; owner replies like "don't go live yet" no longer open a gate; a risk register with an owner and a resolution test for every open risk.

## Your first item: ask Twilio in writing before registering (October 28, 2026)

This comes before everything else in this file. Texting registration is the one step that can't be undone: if Twilio refuses the campaign as "lead generation" (error 30951), it can't be resubmitted. So ask first, in writing. Nothing has been sent; you send it. (D-305, D-322)

- **Sign as "Ask Hava (LLC being formed)"**, with no personal name (WORD-021). Once the LLC exists, sign "Ask Hava LLC".
- **Send the Twilio question** as a Twilio Support ticket. Save the case number and the written answer, and file the answer in the owner portal when it's built.
- **Send the Telnyx question only if Twilio's answer is unclear.**
- **What happens with each answer:**
  - "Yes": register the homeowner campaign, with the homeowner's first text as the opt-in (D-419).
  - "No", or a wording change asked for: change the wording they name, log it, then register; until then the service can run in web-and-email mode (TXT-021).
  - Businesses are email-only, so the question no longer asks about business texts; business texting stays off (TXT-035). (Shortened Oct 28, D-424.)

### To Twilio (send as a Support ticket before registering)

The same text is saved at `/home/claude/hhq/outputs/send_drafts/Twilio_question.md`.

> **Subject:** Eligibility check before A2P 10DLC registration – customer care texts
>
> Ask Hava (askhava.com) is a local quote-request service in Lake Havasu City, AZ. A homeowner texts us first to ask for quotes on a home job; our first reply includes our name, msg frequency, rates, HELP/STOP and Terms/Privacy links. We only text that homeowner about their own request: a few questions about the job (some worded with help from an AI service, from what the homeowner already told us), a request for optional photos, confirmations, "your first quote is in" with a link to their private quote page, and their pick confirmation. The homeowner may send photos by MMS. We send no marketing texts and never text businesses; businesses get job requests by email only. When the homeowner picks a business and agrees to share, that one business receives the homeowner's first name and address so it can do the job. The homeowner's phone number is never shared, and no consent or data is sold or transferred.
>
> Questions:
> 1) Is this eligible as a Customer Care (or conversational) campaign with the homeowner's inbound text as the opt-in?
> 2) Will the privacy-policy sentence "Your first name and address go only to the one business you choose" cause a rejection under errors 30871 or 30951? If so, what wording would you accept?
>
> Ask Hava (LLC being formed)

### To Telnyx (send only if Twilio's answer is unclear)

> **Subject:** Pre-registration question: is this 10DLC use case eligible? (code 708)
>
> Hello. I'm considering Telnyx for SMS and voice. Your 10DLC error-code page lists 708, "Lead Gen/Affiliate Marketing Prohibited." Before I open a brand, I'd like to know whether my use case would be treated that way.
>
> *[Paste the same body as in the Twilio question, from "Ask Hava (askhava.com)" to "sold or transferred."]*
>
> **Questions:**
> 1. Would texts between us and the homeowner about their own request, with the homeowner's inbound text as the opt-in, pass vetting as Customer Care (or conversational)?
> 2. If a campaign is rejected with 708, can it be appealed or corrected?
>
> A short written answer is fine. Thank you.
> Ask Hava (LLC being formed)

## From K2 (the spec), October 27, 2026

**Worth a second look**

1. **Texting STOP (or a bare "cancel") no longer closes a homeowner's open jobs.** The older blueprint closed them; the newer changes file says a one-word opt-out only stops texts. The job carries on through the quote page and email, and ends by "CLOSE 1042", the close button or its normal timeouts. (D-005)
2. **Quiet hours are 8 a.m. to 8 p.m.**, in both Arizona time and the time zone of the person's area code. Replies the person just asked for (STOP/HELP answers, pick codes, a reply within 15 minutes of their text) and urgent safety texts still go out at night. If an area code's time zone is unknown, only hours that are daytime everywhere in the US are used. (D-003, D-025)
3. **"Business hours" for deadlines are 8 a.m. to 8 p.m. Arizona time, every day.** The 2-hour Confirm window and the 1-hour card fix only count during those hours. (D-004)
4. **Fee tiers at the exact edges:** a $500.00 quote is $75 and a $1,500.00 quote is $75; $1,500.01 is $199. The old "major job" flag no longer changes the fee. (D-009)
5. **Recurring prices that aren't monthly** (weekly, every two weeks, quarterly, yearly) are turned into a monthly price first, then counted as 4 months. (D-010)
6. **Masked calls, after 2 wrong PINs:** the line reads back the homeowner's first name and street only to a phone already linked to the business that paid for that job. Anyone else hears nothing and is refused. (D-026)
7. **Quote-count update texts** go out at most once every 3 hours per job. (D-012)
8. **The free first win** counts "first 90 days" from the day you go live (Gate C). (D-019)
9. **Split-job check window for handymen:** 30 days. (D-027)

**Routine (filling a gap or taking the newer rule)**

- Homeowners see quotes from the first one, and businesses have 24 hours (every day) to quote. (D-011)
- Data is kept per the brief's retention table: contact details 180 days after a job closes, photos 30 days, texting records 5 years, money and audit records 7 years. (D-013)
- Sign-in: businesses by emailed link plus a text code on new devices; you by password plus passkey or authenticator, sessions up to 12 hours; homeowners by phone plus a texted code. (D-014, D-015)
- Businesses are paused after 3 complaints in 90 days, not on the first one; every complaint still alerts you. (D-016)
- Licenses are checked against the ROC's daily lists plus a live lookup at each pick; a failed lookup never changes a verified status. (D-017)
- Natural "please stop texting me" counts as an opt-out; the STOP reply says "To use Ask Hava again, text START." (D-006, D-007)
- In an emergency, the safety text goes before the consent text. (D-008)
- Consent replies OK, Yes, Sure and Sí are all accepted. (D-021) *(Replaced Oct 28, D-419: texting in is the opt-in; no reply OK is asked for.)*
- No weekly card limit for businesses; they control volume with their job types, towns and pause. (D-028)
- Spec format: one testable sentence per requirement with its source line, checked by `scripts/trace_spec.py`; written in one session. (D-001, D-002)
- Smaller wording and naming items: D-018, D-020, D-022, D-023, D-024.

## From K2b (category list and fee examples), October 27, 2026

The list is `docs/catalog/categories.yaml`; the fee examples are `docs/catalog/worked_examples.yaml`. A check script recomputed every example from the fee rules and all 32 matched.

**Worth a second look**

1. **39 categories, 37 on.** The 25 from the money model, plus the jobs the legal decisions named (dryer vents, plug-in holiday lights, estate cleanouts, donation pickup, septic pumping, alarms, cameras, home inspection, home watch) and Grok's license-class trades (water softeners and misting, gutters, insulation, pavers and irrigation, epoxy floors). Garage doors and junk removal are listed but off. Pest control is on but never advertised. (D-031)
2. **Judgment calls on licenses:** solar screens need the window-film license (R-65); boat repair and boat detailing need no license; dock, boat-lift and seawall work goes only to licensed contractors; handymen get cards only in handyman, plumbing, pool repair, appliance repair and cameras, and never for gas appliances. Each row has a note saying where its rule came from and what a lawyer might still check. (D-032)
3. **Fractions of a cent round down.** This only ever matters right at $1,500: a $4,500.01-a-year service works out to $1,500.0033 over 4 months, and a $1,500.00–$1,500.01 range has a midpoint of $1,500.005. Both count as $1,500.00, so the fee is $75, not $199. At $500 it never changes anything. (D-033)
4. **One-time jobs from recurring businesses are not counted as 4 months.** A $300 move-out clean from a house cleaner is a $300 job, so the fee is $25. Only the job types listed as one-time for that category (deep or move-out cleaning, green-pool cleanup, yard cleanup, termites, storm checks) can be quoted this way. (D-037)
5. **A handyman quote of exactly $1,000 is refused** (the law says "under $1,000"), and a range is judged by its top: $700–$1,100 is refused. A $1,200 car detail is fine, because the limit is only for construction work. (D-035)

**Routine**

- Trip-fee quotes use a set fee per category: $25 for most, $75 for bigger jobs like boat repair, moving, painting and roofing, $199 for AC replacement. (D-034)
- Examples cover the tier edges ($499.99 is $25; $500 and $1,500 are $75; $1,500.01 is $199), the $150-a-month pool account ($600, so $75), weekly, every-two-weeks, quarterly and yearly prices, ranges, repeat customers ($0) and the free first win ($0, with $75 recorded as waived). (D-033)
- The check uses one new library, PyYAML, to read the list; it is MIT-licensed and the vulnerability scan found nothing. (D-036)

**Follow-ups (not done in K2b)**

- The K2b reviewer raised four non-blocking points (review items 4, 5, 8 and 9) that the coordinator deferred to later tasks rather than fixing here; the review record has the details.

## From K3 (conflict check and open questions), October 27, 2026

Claude re-read the spec, the category list, the changes file, the build brief and the v9.3 blueprint against each other and settled 52 open points itself (D-038 to D-089). No question was sent to you. Where a choice changed a spec line, that line now names the decision.

**Worth a second look**

1. **The "full site" Twilio wants to see goes up at Stage 0.5, as static pages.** Twilio says register only once the full site is live, but the full app can't go live before Gate C, and Gate C needs the registration. So the Stage 0.5 page you approve will be every public page of the final site (including the request page showing the exact consent text), with a "requests open soon" note. No texting number is shown until Gate C; the page says it will appear when requests open. Nothing takes requests, sends texts or charges cards until Gate C. Your Stage 0.5 go still comes first. (D-041)
2. **Emergency jobs can text at night.** If a homeowner chooses "emergency", that job's cards go out at any hour, but only to businesses that ticked "after-hours emergencies". Other businesses get the card at 8 a.m. At night the homeowner gets only the pick, confirm and connect texts for that job (their pick code, "the business confirmed", who is calling); everything else waits for 8 a.m. The rules allow this because only non-urgent texts are barred at night, and the homeowner chose emergency service after the safety text. (D-054)
3. **When Ask Hava can't text someone** (they texted STOP, or texting is switched off), their pick code goes by email instead. It only goes to an email they gave in their own conversation with us, never one typed on the quote page, so a forwarded link still can't be used to pick. (D-050)
4. **After the 180-day purge the phone number is kept, and only the number.** Name, address, email and photos are deleted. The number stays, encrypted, next to its consent and STOP records for the 5-year texting-records period, so a STOP keeps being honored and consent can be proved. The privacy policy says this. (D-079)
5. **Refund rules that go in the business terms:**
   - a homeowner who cancels gets the business refunded unless a real call already happened (someone answered and talked for 45 seconds or more) (D-048);
   - a business that pays and then never calls is not refunded; it's recorded as a no-show and you're alerted, and the business terms say so (D-047);
   - the "couldn't reach the homeowner" refund uses the call log even when the homeowner chose email contact. The business sees "homeowner prefers email" and is told to email, but the masked line still opens so its call attempts can count. That's simplest, but a business could email, get the job, and still be refunded after two unanswered calls. (D-049)
6. **Repeat customers are free until the 180-day contact purge.** After that we can't recognise them. Rather than keep a fingerprint of their number, we let the match lapse. If a business shows you a missed repeat, refund it from the owner portal. (D-069)
7. **Every sign-up still needs your approval,** as in v9.3, together with the identity code and the license or city-list check; none of the three is enough alone. Flagged sign-ups are marked in your queue. Identity codes and letters always go to contacts on a public record (the state record, or Lake Havasu City's business-license list for unlicensed trades), never to a number the business typed in. (D-059, D-060)
8. **License checks:** every license is checked once a day, plus one live lookup when a homeowner picks. Confirm uses those results rather than a second lookup. (D-056)
9. **Sub-licenses:** an AC-only HVAC license (R-39R) gets only AC jobs, and a drains-only plumbing license (R-37R) only drain jobs. The category list doesn't record this yet, so a later task must add it before any matching code is written. (D-058)
10. **Moves starting or ending outside Arizona are refused**, not just moves leaving the state. (D-082)
11. **The "how did it go?" message after Done asks for private feedback to Ask Hava only.** It's never shown publicly or used to order quotes, because rankings are off-limits. (D-083)
12. **Switching to flat fees** sets each job type's fee to its category's trip-fee tier by default. Each business must accept a new card authorization before it can be charged under the new mode. (D-072)
13. **Losing quoters hear "This job is no longer active." when the job actually ends**, not at the pick, because a no-show can reopen the job. (D-044)
14. **Your "release" button can't release contact details on its own.** It only completes or re-sends a release for a pick that's already paid (or a recorded free win). (D-074)
15. **Someone who texted STOP gets no text until they send START,** even if they text us again. We reach them by email or put them on your call-back list. (D-053)

**Routine (filling a gap or taking the newer or higher-ranked rule)**

- Process: no K3 questions went to you, and the brief's names for checks and branches win (D-038, D-039). The real AI is first tested in Phase 2 from the test site (D-040).
- Quote timing: each business gets 24 hours from when its own card actually went out. A business that qualifies later still gets the card. Quotes stop once the picked business taps Confirm (D-042, D-043).
- No job waits forever: a failed pick's quote is withdrawn and the 3-day clock restarts. A connected job with no answer closes 7 days after the day-14 check-in (D-045, D-046).
- Emergencies no longer close a request early (D-055).
- Web chat shows the consent text first. A phone number typed there gets no texts beyond the consent text until that phone replies OK. The consent text and web form say users must be 18 or older (D-051, D-052). *(Replaced Oct 28, D-419: starting the chat is the opt-in, and a typed number gets only a code until the code is typed into the chat.)*
- Language: the first consent text goes in Spanish when the first message reads as Spanish. AYUDA works like HELP. Businesses can pick Spanish texts. Every text the app writes starts "Ask Hava:", and Twilio's code texts carry the name "Ask Hava" (D-063 to D-066). Native-speaker review of the Spanish texts is a Gate C checklist item (D-067). *(Changed Oct 28, D-427: Spanish conversations start switched off; only the Spanish safety texts stay on, checked by two-AI back-translation before launch; a paid review comes before Spanish is switched on.)*
- "2 YES" with several open jobs asks which job first. A text pick defaults to a masked call (D-068).
- Money details: near-tier-line flags (3 of the last 10 quotes within 5% under $500 or $1,500), PROBLEM replies flagged to you, cards only (no bank debits), and a card saved at the first paid Confirm for businesses with no free win (D-070, D-071, D-073, D-089).
- Operations: which alerts count as High for safe mode, High alerts can text you at night, and a fixed masked-number pool that the app never adds to by itself (D-075 to D-077).
- Insurance is a yes/no the business reports, never verified or tracked (D-061). A business that texts STOP is paused (D-062). The "Reply LINK" text goes to the business's main phone, not the unlinked one (D-078).
- No AI calls at all on real requests until zero retention is signed; the Phase 2 test of the real AI on fake data is still allowed (D-080). Handymen certify each quote on the portal form, and the split-job check covers the same category or job type (D-081).
- The quote page has no sorting, and quotes from businesses that become ineligible show as "no longer available" (D-084). Businesses can set their own quiet hours, but only narrower than 8 a.m. to 8 p.m. (D-085). The service area is a towns list starting with Lake Havasu City (D-086).
- Google Search Console verification is kept (D-087). Twilio registration follows the changes file: Customer Care, no pre-clearance, and the new privacy sentence (D-088).

**Follow-ups (files K3 doesn't own)**

- `docs/sources.md` still says "stop and ask Casey" for brief-vs-changes conflicts. The brief overrides it (D-038).
- `docs/catalog/categories.yaml` needs per-job-type scope for R-37R and R-39R; it's listed in `docs/decisions.md` for K6 to queue (D-058).

## From K4 (architecture, threat model and versions), October 27, 2026

Claude drew up how the app is split into parts, wrote the security threat model, and chose exact library versions. Eleven choices were made on its own (D-090 to D-100). None needs anything from you now.

**Worth a second look**

1. **Who can see homeowners' private details.** Names, phone numbers, emails, addresses, photos and the homeowner's own message text are kept locked (encrypted). Only five parts of the app may unlock them, and every unlock is logged: sending texts and emails, releasing details to a business after it has paid, connecting a masked call, the homeowner's own page, and your owner portal when you open a "call this person back" alert. The alert itself never holds the number; you see it only when you open the alert. The part of the app that reads requests sees a cleaned copy with names, numbers and addresses removed. A business's quote is the business's own words and is stored with the quote. (D-093)
2. **Where backups and records outside the database go.** Photos are stored, encrypted, in the database. The nightly backup copy and the running log copies need storage somewhere else, which the sources don't name. The plan is a storage bucket you'd create at the account checkpoint. The default is Cloudflare R2, since askhava.com's DNS is already on Cloudflare. It will be on the account checklist. (D-094)
3. **Texts and calls go only to US and Canadian numbers.** Fraudsters type in numbers from some Caribbean area codes (for example Jamaica's 876) to run up texting bills. Those, and every non-North American number, are refused and told to use email. Canadian numbers stay because many visitors use them. Texting Canadian numbers also brings in Canada's anti-spam law, so it goes on the attorney's review list. (D-100)
4. **Security standard gaps we accept.** The security checklist (OWASP ASVS 5.0.0) prefers more than a texted code for sign-in. Homeowners still sign in and pick with a texted code, as the plan says. Businesses on a device they've used before sign in with just the emailed link. Keys are kept in Railway's settings rather than a separate key safe. All three are listed as known risks. (D-099)
5. **Your second factor:** you can use passkeys, an authenticator app (TOTP) or both. You need at least two in total, plus recovery codes kept offline. Having one of each survives losing your phone. (D-098)
6. **A request that never gets an OK** to the consent text closes on its own after 72 hours, with no reminder and no closing text, because nothing but the consent text may go to a number that hasn't agreed. Once someone has said OK, they get the 24-hour reminder and the "Text us any time to restart" message as usual. (D-095) *(Replaced Oct 28, D-419: consent is recorded with the first text, so every request gets the reminder and the closing text.)*

**Routine (how the app is built)**

- One shared base layer holds settings, the clock, the job timers and rate limits. (D-090)
- Each part keeps its own tables, and a test fails the build if one part reaches into another's. (D-091)
- The app can't edit or delete money and audit records once written; only database upgrades can. (D-092)
- Library versions are the newest that had been out for at least two weeks. One exception: the photo library is newer because the older version had known security holes. A security scan of the full set found no known problems. (D-096, D-097)

## From K5 (test design and the twin), October 27, 2026

**Worth a second look**

1. **The six "business left out" warnings were one bug, and it's fixable.** When both AI readings guessed the wrong trade and the homeowner corrected it ("it's the AC"), the twin forgot the words that said what the job was ("AC blowing warm air") and filed it as "other heating/AC". AC-only businesses and those who hadn't ticked "other" then never got the card; three of those requests got no quotes. The build keeps those words. A scratch copy of the twin with the fix had no warnings left in that run; the first build stage proves it with a real test. (D-102)
2. **The twin couldn't see a broken license rule.** It checks licenses against the same table the app uses, so when we broke the table on purpose (AC-only licenses also getting furnace jobs), 81 wrong cards went out and the twin flagged none of them (seen in a scratch copy; the new check's own tests will prove it). The new check uses its own table, and a written list of matching examples (like the fee examples) comes before any matching code. (D-107, D-110)
3. **The `Twin` check will fail on any problem once K8 builds the gate** (until then it is still the old informational run, because those files are protected and only the harness step may change them). It allows only two kinds of exception. A known problem from the old twin is listed one by one until the twin is updated in the first build stage, which must end with none left. The one permanent exception: a simulated homeowner who deliberately answers a question wrongly, and only when the record shows that, up to a set number per run. The whole twin folder is protected, so its checks can't be quietly weakened. (D-106, D-107)
4. **Questions to homeowners get clearer.** A repeated question repeats the choices; "just a small repair" is read as handyman, not heating; up to three trades can be offered; and words like "water heater" always count, so a job isn't sent to the wrong kind of license on one guess or one wrong answer. (D-103, D-104, D-105)

**Routine (how testing works)**

- Tests are written per behavior, edge and failure, each naming the requirements it covers; every requirement is covered by at least one. Edges: texts may go from 8:00:00 a.m. up to but not including 8:00 p.m.; anything that lasts a set time ends exactly at that time (a 10-minute code is refused at 10:00; "within 90 days" means less than 90 full days). (D-101)
- Deliberate-break tests: the 4-month rule, the fee tiers, the license filter, opt-out and quiet hours are each broken on purpose in many small ways, and the tests must catch every one. (D-108)
- Test data uses fictional phone numbers (555-0100 to 555-0199) and example.com emails only. (D-109)

## From K6 (task graph), October 27, 2026

**Worth a second look**

1. **The build is 146 steps: 139 pieces of work and 7 stops.** Phase 1 has 126 work steps: stage 1 fixes the twin and the catalog follow-ups (8), stage 2 the core (49), stage 3 money (18), stage 4 calls, checks and portals (25), stage 5 the website, owner tools and documents (26). Phase 2, with real test accounts, has 13 work steps. The 7 stops are the account checkpoint, the askhava.com page go, the real-texts question, "Finished", Gate B, Gate C and the first live charge. A script checks that every one of the 431 requirements and every planned test is covered by some step, that nothing depends on itself in a loop, and that no two steps that could run in either order change the same file. (D-111, D-119)
2. **Much more Opus than the build plan guessed.** The brief says money, privacy, security and recovery work is done by Opus, so every step touching those (including the clean-ups, the end-to-end journeys and the real-vendor adapters) runs on Opus: 105 of 139 work steps, against the plan's guess of 1 in 10. That uses the plan's limits faster. The rehearsal (K9) measures real usage; if it's too slow, a logged decision can let Sonnet write test-only steps under Opus review. (D-115)
3. **Your stops are steps in the list:** accounts after Phase 1; the askhava.com page go (nothing waits on it, and after your go you get one message with the exact steps to publish it, since Claude can't deploy to the live site); real texts to your phone only if Twilio's test credentials don't work; "Finished"; your click-through (Gate B); going live (Gate C); and the first live charge. Each can only come after the steps before it. (D-116)
4. **Some checks moved earlier than the build plan's stages.** License list checks and business records come in stage 2, because job cards can't go out without them. (D-112)

**Routine**

- Changes to protected files (the twin, stand-ins, workflows, the deliberate-break list, the task-graph checker itself) happen only in steps marked "harness" with an Opus review. (D-113, D-114, D-118)
- The v9.3 blueprint's "build tests T01–T24" are never defined anywhere, so coverage is checked against the test design instead. (D-117)

## From the round-2 simulation fixes ("Fix it all"), October 27, 2026

You said "Fix it all" on the round-2 simulation findings. Every fix is in the spec now, logged as D-127 to D-162. Nothing is being built: Gate P still holds until you say "approved to build". The items below change something you had decided or been shown before, so they come first.

**Changes to earlier decisions: please look at these**

1. **Clean business sign-ups now go live on their own (replaces D-060).** Before, every business waited for your approval. Now a business whose identity code is done and whose license or city-list check passes, with nothing flagged, is switched on automatically, and you see a list of who went live. Anything odd (a name that doesn't match the record, the mailed-letter path, a fraud signal) still waits for you, and your approval alone still never switches anyone on. You can pause any business at any time. Why: in the simulation, approvals were most of your weekly time, and in a crowded launch half the businesses waited more than 18 days. If you'd rather keep approving every one by hand, say so and it goes back. (D-145)
2. **Safe mode no longer stops texts (changes D-075's effect and the brief's wording).** When you're away and a serious alert isn't acknowledged for 24 hours, the app now stops only charging cards and handing out homeowner details. Texts keep going, so safety texts, STOP confirmations and quotes are never held. (D-133)
3. **Backup contact for safe mode: your decision, still open.** The spec still says there is no backup person. Nobody has been named, and Claude won't name one. The working answer: a texting-delivery alert that clears up by itself (the next 50 texts go through fine) is acknowledged automatically and listed for you, so it can't start safe mode while you're away. Every other serious alert still waits for you. If you want someone to be able to acknowledge alerts while you're gone, tell us who and what they may do. (D-134)
4. **More replies count as "yes" to the first text (changes D-021), and people who answer something else get the first text once more (changes D-095).** "okay", "yes please", "Y", "yep" and Spanish "si" (without the accent) now count. Any other answer gets the consent text once more, and someone who never answers gets it one last time at 24 hours. Before, they heard nothing, ever. (D-127) *(Replaced Oct 28, D-419: texting in is the opt-in; no reply OK is asked for.)*
5. **A bare "CANCEL" from someone with an open request now pauses that request (refines D-005).** It still stops all texts, as the law requires, and it still doesn't close the job. But no business can confirm, be charged or get the address until the homeowner picks or closes on their quote page or by email, and they're told the request is still open. (D-129)
6. **Short answered calls now count as talking (changes v9.3's 45-second rule).** A business whose call was answered by a person, even briefly, no longer gets the automatic "couldn't reach the homeowner" refund. In the simulation about 6 in 10 of those refunds went to businesses that had actually spoken to the homeowner. (D-141)
7. **Losing businesses hear sooner (refines D-044).** When the chosen business pays, the others get "The homeowner picked another quote." right away, and "This job is no longer active." still goes when the job ends. The winning business no longer gets that second text. (D-150)
8. **The handyman split-job check is narrower (refines D-081).** The same handyman can come back to the same house within 30 days for a different small job, unless the two jobs share a job type or together reach $1,000. (D-154)
9. **A business owner who texts the main number gets the sign-up link first**, not the homeowner consent text. And someone whose first text is just "HELP" gets the help reply first. These are the only exceptions to "consent text first", besides the emergency safety text. (D-131, D-132)

**Fixes that don't change an earlier decision**

- Night emergencies: a business's quote for an emergency the homeowner chose is texted to them at night instead of waiting until 8 a.m. (D-136)
- More danger words get the safety text at once: buzzing, melting, sizzling, propane, carbon monoxide, CO alarm, and "hot" when an outlet, breaker or similar is named. Plain "hot water heater" doesn't trigger it. (D-137, D-138)
- A failed pick no longer closes the job while other businesses still have time to quote. (D-140)
- A homeowner who chose email contact isn't treated as a no-show because the business emailed instead of calling. (D-143)
- During a texting suspension, emergency messages raise a critical alert, the site banner turns on by itself, and businesses get their notices by email. (D-144)
- The privacy scrubber catches "im steve" and dashed phone numbers, and name-and-address answers never go to the AI. (D-146)
- A homeowner can change their pick before the business confirms; businesses can confirm by texting back "CONFIRM 1042" after seeing the fee; the 2-hour confirm window starts when the pick text arrives. (D-147, D-148)
- A price the AI read from a text is always shown back to the business to confirm. (D-149)
- Smaller items: second free win through a DBA closed (D-151); "join in the first 90 days" means the sign-up date (D-152); no double card charge after a timeout (D-153); "own or rent?" is asked when unsure (D-155); no double texts after a restore (D-156); wider gas word list (D-157); overnight updates merged into one text (D-158); recurring quotes must say per month, week, etc. (D-159); the masked-number pool starts at 10 numbers (D-160); card timers stop while charging is paused (D-135); opt-outs during a texting outage (D-130); quiet-hours rule for unknown area codes dropped (D-139); numbering note (D-161); two pairs of planned tests that couldn't both pass were fixed (D-162).

## From the round-3 simulation fixes, October 27, 2026

The round-3 simulation showed that two of the round-2 fixes caused new problems. Both are now fixed (D-163, D-164). Nothing is being built: Gate P still holds.

**Changes to something you saw in the round-2 fixes**

1. **Texting-delivery alerts are quieter (changes D-134).** The round-2 rule ("fewer than 95% of the last 50 texts") went off on normal noise several times a month, and right away again after you acknowledged one. Now it alerts when fewer than 90% of the last 50, or fewer than 95% of the last 200, texts get through. Only one such alert is open at a time, and it clears itself once 97% of the last 200 get through. The backup-contact question above is still yours to decide. (D-163)
2. **Emergencies reach businesses first, and the questions come after (refines D-146 and D-155).** When someone with an emergency says they're safe and wants urgent service, the job goes to after-hours businesses as soon as the ZIP code is in. "Do you own or rent?" and the name-and-address question come right after. Nothing is released to a business until the address is in. (D-164)

## From the round-4 simulation fix, October 27, 2026

1. **Street names no longer set off the emergency text.** The danger-word list matched "Smoketree Ave", so a homeowner who just typed their address got the "if you smell gas, leave now and call 911" text. Addresses are now skipped by that check. (D-165)

**Still your decision (not changed by any fix):** during a texting suspension, homeowners with no email on file can't get the safety text. The changes file rejected a backup texting number. One option is an automated voice call that reads the safety text, but that has its own consent and cost questions, so it's yours to decide. Until then, emergencies during a suspension raise a critical alert to you (D-144).

## From K9 (the rehearsal), October 27, 2026

The runner tried itself out on three harmless practice tasks before any real building. The full proof is `docs/rehearsal.md`. In short: the passing task merged, the failing task was blocked and never merged, and the task that hit a pretend usage limit was finished after the reset. Nothing is being built: Gate P still holds until you say "approved to build".

**Worth a second look**

1. **Two schedulers are starting runners, and only one should.** (a) "Ask Hava build runner (hourly)", set up through the API, wakes one long-lived session (on Opus) at 7 past each hour. (b) "Ask Hava build runner", the one you made on the routines page, starts a fresh Sonnet session at 50 past each hour. The long-lived session (...W8Ex...) held the lock on the rehearsal, but two fresh sessions from (b) worked anyway: ...W9x5... finished a practice task at 8:11 p.m. UTC and ...W6ng... marked it done at 8:14. The lock holder tried the same task at 8:12, lost the race and stood down. Git stopped a double merge, so no harm was done. The fix: keep (b), delete (a), and treat a lock held by another session as "stop", always. (D-171)
2. **Please check one setting on routine (b), and delete (a).** On the claude.ai routines page, open "Ask Hava build runner" and confirm it has the trigger "Pull request → closed, merged into main"; add it if it's missing. Then delete "Ask Hava build runner (hourly)". Claude couldn't see GitHub triggers from here. The fresh sessions starting right after merges suggest the trigger is there, but that isn't proof. Until it's confirmed, the build counts on the hourly run, about one task an hour, around the clock while limits allow. With the trigger, tasks run back to back. Nothing waits on this. (D-169, D-171)
3. **How fast it goes.** Each kit step took about 10 to 30 minutes, so one task an hour is the expected pace without the trigger. How much of your plan's limit that uses can't be seen from inside a session; the rehearsal measured tokens per model instead, mostly from K0 (`kit/schedule.json`). (D-169)

**Routine**

- The model check works: each worker's record shows exactly which model ran. The call that starts a worker takes "haiku", "sonnet" or "opus" rather than the full model name, so the runner checks the full name in the record. (D-170)
- Stripe's test server can't run inside a session (no Docker there), so it runs only in GitHub's checks; sessions use the build's own fake Stripe. (D-167)
- Browser tests can run inside a session; the browsers are already installed. (D-168)
- The runner ran the rehearsal itself, without a separate task prompt. Two practice tasks skipped the second-reviewer step (each was a 6-line note), the failing one wasn't retried (it fails on purpose, and the retry path is already tested offline), and two practice tasks were open at once (safe, because the failing one could never merge). The pickup after the pretend usage limit was done by sessions that ignored the lock, so the runner's own pickup is proven only by offline tests. This report had one round of Opus review. (D-166)

## From the business-side fix plan ("Make all the changes you recommend"), October 27, 2026

You approved every recommendation in the business-side fix plan. All 16 quick fixes (section 3A) and all 20 yes/no answers (section 3B) are now in the spec, with a test design and task for each. Nothing is built, and Gate P still holds. The plan numbered its decisions from D-166, but the rehearsal had already used D-166 to D-171, so these are D-172 to D-207. The frictions came from 29 AI-simulated businesses, not real people.

**Open items for you**

1. **The safety voice call (B19): now the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision (D-367).** During a texting suspension, a homeowner with no email whose own message matched a danger word gets one automated call from the Ask Hava number that reads the safety text. It rests on the homeowner's own just-sent request, not on the narrow "emergency purposes" exemption. That reading is a research-based judgment, not legal advice. Treat it as unconfirmed; the call stays off (CALL-019) unless you later ask for a spec change after reading the memo. Your critical alert still fires either way. (D-206)
2. **Fix the pitch and flyers by hand before any flyer goes out (A1, A13).** The prototype and the go-to-market pitch live outside this repository, so only the spec could be changed. The spec now stops the build from copying the errors (WEB-018, WORD-017). By hand, change these: ongoing services count as 4 months; remove the "What a lead can cost elsewhere" table, or keep only IRS, SEC or FTC figures with the source on the page; remove the pest row; use "Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens."; remove "Skip tenant requests" and the identity "Email me" choice; replace "no bidding wars" with "You quote once. No bidding rounds, no paid placement."; add "Every card says how many businesses got it." and the five objection answers from friction report section 8.2 that match your answers. (D-172, D-184)
3. **Recruit about 2 to 4 businesses per trade** until a trade averages about 1 confirmed pick per business per month. Open small trades later, or with 1 or 2 businesses. Put this pace in the go-to-market plan, section 3.3. There is still no cap, and a business that finds Ask Hava on its own can still join. If a trade ever has 7 or more businesses and its typical job gets 5 or more quotes two months in a row, the owner portal flags it, and a 5-quote limit comes back to you as a decision. (D-189)
4. **Start the founding interest list yourself (A10).** Note each business, its trade, how it would like to be reached and its OK to be contacted once at launch. Then sign each one up in person during launch week. Nobody can sign up before Gate C, and the list must never be built from the ROC or city lists. (D-181)
5. **The business data page (B16): now the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision (D-367).** Every line on it must be exactly true. It covers what's kept and for how long, who sees it, no call recordings, never asking about workers, police or others getting data only when a law requires it (such as a subpoena or warrant), and that you don't use Ask Hava data in any other job. (D-203)
6. **Whether to mention your day job (C8).** The "Who runs Ask Hava" block leaves it out until the interviews answer this. (D-183)
7. **Checked at build time:** whether the city license list has a date field. If it doesn't, no-license cards say "City business license on file" with no year. (D-190)

**Pending validation: needs real contractor interviews (section 3C, not applied)**

None of these blocks the spec. Each touches a number that is now a setting, or a wording choice, so interview answers change numbers, not code. The "Q" numbers refer to the interview script in friction report section 10. Interview rules: research, not selling; ask about past behavior; no recording without permission; notes by business type only in any sheet near an AI tool; never use the ROC or city lists to choose whom to interview.

- **C1. How stale are ROC and city-list contacts, and does the ROC's online update fix them?** Could reopen the in-person check (B7), and must be answered before the first sign-up. Q14, plus new: "If the code went to an old number, would you update your ROC record online?"
- **C2. Reaction to "Sent to __ businesses": what number makes them skip, and what feels fair by trade?** Sets the pacing target and the revisit trigger (B1, B2). Q6, Q5. Must be in before launch.
- **C3. Will they sign up on the spot with you during launch week?** This is the funnel's biggest assumption (A10). Q15. Must be in before launch.
- **C4. Does "licensed since" matter, and what would they write in "About us"?** (B3) Q8.
- **C5. Who reads the pick text, and is 2 business hours workable with every phone notified?** Could reopen B4 or B5. Q4, plus new: "If the pick text went to you and your office at once, could one of you confirm within 2 hours?" Must be in before launch.
- **C6. What is a new recurring client worth, and is $75 acceptable for an ongoing service?** Could reopen B9. Q12.
- **C7. What Spanish-first owners need in Spanish, and what they want promised about data.** (A9, B16) Q18.
- **C8. Is your having a full-time day job a plus, a worry or nothing?** (A12, B16 wording) New: "The person running this has a full-time day job. Does that matter to you, either way?"
- **C9. Would BUSY <days> keep them signed up through the busy season?** (B11) New: "When you're booked out, what do you do about new requests today?"
- **C10. Minutes per quote, and how many unanswered quotes before they stop.** (B1, B2 pacing; B6) Q7, Q9. Must be in before launch.
- **C11. Would the loss text ("4 quoted; the picked quote was lower") make them quote again, or quit?** (B6) Q9; show the loss text on paper.
- **C12. Movers and others who price by the hour: what quote format works?** (post-launch item L4) New, movers only: "How do you price a local move in writing?"
- **C13. $25 locked for a year against a possible later $39: does the lock matter?** (B10) Q11.

**Worth a second look**

1. **Every job card now says "Sent to N businesses."** The business portal also shows how many got the job and how many quoted so far. There is still no cap. (D-188, D-189)
2. **Losing businesses learn a little more.** When 3 or more businesses quoted, the "picked another quote" text adds how many quoted and whether the picked quote was lower than, about the same as (within 10%) or higher than theirs. It never gives amounts or names. A "Your numbers" panel shows each business its own month. (D-193)
3. **Team members.** An owner can add people with "Cards and quotes" and/or "Confirm and billing". The pick text goes to the owner and every "Confirm and billing" phone and email, with one reminder after 60 minutes. A texted CONFIRM counts only from those phones. Each person signs in separately, and each team phone gives its own texting consent and has its own STOP. (D-191)
4. **The Confirm window stays 2 business hours,** now as a setting. If late answers stay above 5% after the plan's validation run, it moves to 3 hours for non-emergency jobs. (D-192)
5. **Ongoing services are capped at a $75 fee.** A weekly cleaning that used to cost $199 is now $75; a $150-a-month pool account stays $75. The worked examples changed to match: the $400-a-month turnover cleaning (W20) is now $75, and a new $160-weekly cleaning (W33) shows the cap. Businesses accept a new card-authorization version before their next charge. (D-196)
6. **The fee stays $25 / $75 / $199, with no move to $39.** Businesses that join in the first 90 days after launch keep their join-date amounts for 12 months. Revisit $39 after 6 months of real data. (D-197)
7. **The free first win also counts from when a trade opens.** A business qualifies if it joins within 90 days after one of its trades is switched on. That includes a waitlisted business that joined earlier. (D-195)
8. **A failed license lookup now waits 72 hours, not 24, before a pause.** The business is warned at 24 hours and can't Confirm while its status is unknown. A pause that clears itself needs no review from you. (D-199)
9. **No in-person ID check (B7: no), and no sharing of the homeowner's number (B14: no).** Instead, sign-up shows the masked record contact first and calls landlines by voice first. "That number is old" walks the business through updating its ROC or city record and resumes on its own. The homeowner's details text adds "Tip: on your first call, ask which number to text." (D-178, D-194, D-201)
10. **You are named as the contact for charge questions and sign-up reviews,** with a 1-business-day reply target. An "away until <date>" setting tells businesses when you'll answer, and it changes no timer. Businesses can set a monthly fee limit. There is still no backup person. (D-204, D-207)

**Routine**

- Sign-up starts with the trade list marked "Open now" or "Coming later". Coming-later trades join the waitlist and are told "Your join date is kept." (D-175, D-176)
- A no-license business not yet on the city list waits as pending and activates on its own when the list shows it. (D-177)
- Anyone can fill in the sign-up form, and the owner just reads them the code. (D-179)
- A plain-words "How you're charged" box appears on sign-up and on the business page. It says "It's an introduction fee for a homeowner who chose you." and "A new fee never applies until you accept it." The fee still stands once the business has talked to the homeowner. (D-173, D-205)
- Businesses get call reminders 24 and 48 hours after a release when they haven't called, so nobody loses a refund without warning. (D-174)
- Spanish business page, sign-up and terms summary, marked for native-speaker review. (D-180)
- A sample job card for each open trade (never pest), and a "Who runs Ask Hava" block that uses the LLC mailing address, never your home. (D-182, D-183)
- The quote form shows the trip-fee tier before a business submits. The handyman certification box sits next to the price. (D-185, D-186)
- An honest done screen: "You're one of <n> businesses in <trade> so far." (D-187)
- Quote cards show "ROC license since <year>" and a screened 140-character "About us" line. There are no ratings or hire counts. (D-190)
- Intake answers, such as tank type or window count, show as fields on job cards. (D-202)
- PAUSE, RESUME and BUSY <days> text keywords. STOP from a team phone stops only that phone. (D-198)
- Businesses see each complaint, with no homeowner details, and have 5 days to reply. (D-200)
- A business data page, in English and Spanish. (D-203)

## From the three-angle fix plan ("do whatever research you need"), October 28, 2026

You asked for research and the most ideal changes before the simulations run again. The business, homeowner and owner reports are now one plan, `/home/claude/hhq/outputs/sim_v7/Three_Angle_Fix_Plan.md`, and its changes are in the spec as D-208 to D-269. Nothing is built, and Gate P and build_hold are unchanged. The order used was: safety and legal fit first, then your time, then homeowners, then businesses, then profit. The frictions came from AI-simulated people, not real ones. Nothing in this round spends money, adds a vendor or signs an agreement. Those items are listed below for you to decide.

**To buy, sign or decide (the spec already works without each one)**

1. **An answering service for call-backs (recommended).** Example: Ruby, at about $250 a month for 50 minutes or $395 for 100 minutes. Those are published prices, reported by a competitor in August 2026, so check them first. It would save about 7 to 16 minutes a week, and almost all the work during a texting suspension. The trade-off: it becomes a data processor that sees homeowner phone numbers, so it needs a privacy-policy line and a confidentiality agreement. **Without it:** you make call-backs within 4 days, or within 24 hours for a job marked urgent or emergency. (D-226)
2. **Sign the zero-retention AI agreement.** This is the one change most simulated businesses asked for, because it lets photos go on job cards after screening. **Without it:** cards have no photos (CARD-013).
3. **A maintainer on retainer** for the license-list reader and updates. The cost is unknown. **Without it:** while a list fails, a live lookup runs for each business, so statuses stay current, and you get an alert at 12 hours. (D-230)
4. **5 more masked numbers** (10 to 15), at a few dollars a month. **Without them:** numbers are shared with PIN routing in busy weeks. (D-231)
5. **Register the masked numbers** with the Free Caller Registry and the carriers' portals, and optionally buy branded caller ID (paid). The aim is to stop the first business call showing as "Spam Likely". The registry appears to be free, but it's an account you'd create yourself. Test it first: call 5 to 10 friends on different carriers and ask what their screen showed.
6. **Now the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision (D-367).** It covers the safety voice call, which now also goes when an email is on file (D-206, D-210), and whether a safety call to a number that replied STOP could ever be allowed (it is not done now). It would also cover the heat text (D-208) and the tenant text (D-216). The wording is generic information either way.
7. **Your department's outside-employment rules.** The plan assumes no Ask Hava work on duty beyond a 1 to 3 minute acknowledgement at a break.
8. **Before launch week:** ask each founding-list business to look up its own ROC or city record on its own phone and fix the phone and email. Never use the lists to do this for them.

**Fix the pitch by hand (D-268).** The pitch file isn't in this repository: `/home/claude/hhq/outputs/gtm/Ask_Hava_GoToMarket_Plan_REVIEWED.md`.
- **"No bidding wars"** is still on lines 159, 194, 312 and 391. Use "You quote once. No bidding rounds, no paid placement."
- **Line 159** ends "Can I leave this card and check back next week?" Ask instead to add them to the founding list and sign them up together in launch week.
- **The ongoing-services line** on lines 129, 177 and 398 needs "capped at $75".
- **The free-win line** on lines 159, 180, 195, 234, 235, 416 and 559 should read "Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens."
- **The pest answer** on lines 218 and 223 says "not at launch". The spec lets licensed pest operators join as a neutral item in the sign-up list, and pest control is never advertised. Say "Licensed pest operators can sign up; Ask Hava doesn't advertise pest control."
- **Worth adding:** "The homeowner sees every quote and picks one business: you."

**Worth a second look**

1. **Your week.** You work in one 30-minute window plus a 10-minute mid-week check. Your phone only buzzes for four things:
   - a safety alert where the automatic call reached no one;
   - the app still down 15 minutes after its automatic restart;
   - a Twilio suspension;
   - a money mismatch that is still there the next night.

   Everything else comes in a weekly digest email. The owner simulation puts this at about 20 minutes a week with an answering service, and about 25 to 35 without one [sim]. (D-218, D-219)
2. **Sign-up reviews and charge questions now have a 4-day target**, not 1 business day, counted in calendar days. Fewer sign-ups get flagged now, because a city-list match on the trade name or owner name counts, and the waitlist flag is gone. Businesses get status updates at their own email and phone. (D-223, D-253, D-255, D-256)
3. **Heat.** Every request asks "How soon do you need this?" A broken AC or cooler in the heat gets a heat-safety text at any hour, then the emergency path. That text says to call 911 for confusion, weakness or fainting, and to get somewhere with AC. It never points to 211, which lost its live operators in August 2026. (D-208)
4. **HOLD.** On a non-emergency job, the owner or a "Confirm and billing" phone can reply HOLD once to add 2 business hours. The homeowner is told when they'll hear, and can still choose another quote. (D-252)
5. **Quote facts.** Every quote now states the same short list:
   - whether the trip fee counts toward the repair;
   - whether parts are included;
   - whether a permit is included;
   - the earliest visit;
   - whether they speak Spanish on the phone or on site.

   The business name shows on each quote, with the same "check it yourself" line on every card. Homeowners can't send free-text questions; this replaces that idea. (D-233, D-234)
6. **Call windows and missed calls.** The homeowner picks a call window. Only call attempts inside it count toward the "couldn't reach them" refund. After the first missed call, the homeowner gets a text with the number to call back. (D-235, D-236)
7. **Complaints** come to you once, after the business's 5-day reply window, unless they mention a safety word. A PROBLEM reply tells the homeowner a person reads it within 7 days. (D-222)
8. **The owner is told** whenever a team member confirms a pick or links a phone. Only the owner and "Confirm and billing" phones can PAUSE, BUSY or HOLD. Removing a member unlinks their phones. (D-258, D-259, D-260)
9. **No "hired no one" credit yet.** Instead, a trade is flagged for your monthly look if more than 30% of its connected jobs end with "didn't hire" for 2 months running. (D-251)

**Routine**

- Gas texts say to call the gas company before getting quotes. (D-209)
- Every pick asks who will let the business in. Ask Hava never stores lock codes. (D-212)
- The "who's calling" text adds "get changes in writing, don't pay in full up front." (D-213)
- Privacy:
  - plainer privacy lines and a homeowner data page;
  - the business terms limit the homeowner's details to that job;
  - the business data page adds notice of legal demands and retention in days. (D-214, D-215, D-217)
- Tenants get a "your landlord may be responsible" note. (D-216)
- Fewer alerts and checks:
  - alerts acknowledge themselves when they clear;
  - the spot check is monthly;
  - receipts link a "Why was I charged?" page;
  - dispute evidence is filed for you 2 days before it's due;
  - unreadable business texts get an automatic reply. (D-220, D-221, D-225, D-228, D-229)
- Calls to the Ask Hava number get a short recorded greeting, with no voicemail and nothing forwarded to you. (D-227)
- Homeowner texts:
  - a plainer first text that says texts are automated and HELP reaches a person;
  - more agreement words accepted;
  - LIST sends the quotes by text;
  - expectation texts ("Sent to 6 businesses…");
  - check-in replies LATER, ONGOING and OTHER. (D-237, D-239, D-240, D-241)
- Uncovered jobs are refused right after consent, and a "What we cover now" page lists what's covered. (D-242)
- Businesses:
  - the fee shows on the quote form for every quote;
  - "Several businesses quoted" replaces the count in small trades;
  - waitlisted businesses get a notice when their trade opens (the price lock that started then was dropped, D-1494);
  - "Your numbers" adds picked → finished;
  - a 3-line fee summary sits on top of the box. (D-248, D-250, D-261, D-262, D-263)
- Not adopted: see plan section 3 (D-269).

**New things to test with real people**

- **Homeowners:**
  - Do the quote facts answer what they'd want to ask?
  - Do they answer the first call after a "who's calling" text?
  - Would LIST help someone who doesn't open links?
- **Businesses:**
  - Would they use HOLD?
  - Do they want the owner alert?
  - Is 4 days for a sign-up review acceptable?

## From fix round 8 ("Ok fix everything we need to"), October 28, 2026

You asked to fix everything the round-7 simulations and the ChatGPT and Grok research found. The plan is `/home/claude/hhq/outputs/sim_v8/Fix_Round_8_Plan.md`, and its changes are in the spec as D-270 to D-302. Nothing is built, and Gate P and build_hold are unchanged. The order used was: safety, your time, businesses, homeowners, then legal fit from the research. The texting channel itself (which messages go by text, the Twilio campaign wording) is left for the separate messaging review. The frictions came from AI-simulated people, not real ones. Nothing here spends money or signs anything.

**To decide, ask or buy (the spec already works without each one)**

1. **Ask Twilio in writing whether Ask Hava's flow is allowed.** (Now drafted at the top of this file; see "Your first item", D-305.) Describe it exactly: anonymous job cards go to several opted-in businesses, quotes are shown unranked, the homeowner picks, and the picked business pays a fixed introduction fee before it gets the first name and address. Save the case number and their answer. The research's biggest risk is that this gets classed as "third-party lead generation". (D-302)
2. **TCPA questions: now the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision (D-367).** The automatic safety voice call stays **off**: its switch still needs a recorded attorney approval, and since you're not hiring one now, it stays off unless you ask for a spec change. Every emergency message during a texting outage pushes to your phone. Questions for the memo:
   - Does STOP also cancel calls?
   - What does the FCC opt-out rule reported to start **Nov 25, 2026** mean for Ask Hava (as reported by research; verify the date)?
   - Can you call after a texting suspension?
   - Is keeping a scrambled (hashed) phone number enough proof of texting permission?
   (D-275, D-298)
3. **Sales tax (TPT): now the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision (D-367).** The introduction fee may not be taxable at all, so don't get a TPT license just in case. You can still send ADOR (the state, not a paid adviser) the exact question in the research (Part 4 §3); a TPT license, if needed, is your filing. If they say it isn't taxable, the receipt line "Tax included." (D-225) should change; tell Claude and it will. (D-302)
4. **Stripe's written OK** for the introduction-fee flow and merchant category, before the first charge. (D-302)
5. **Insurance quotes (still recommended; insurance is cover, not legal advice, D-367).** Get general liability and tech E&O quotes, and maybe cyber. The research estimates about **$1,300 to $5,450 a year** in total; that's a planning range, not a quote. Tell the insurer the whole model (AI intake, quotes from several businesses, masked calls, addresses, the safety texts), and ask in writing what is excluded. (D-302)
6. **Setting up the LLC.**
   - A statutory agent hides only the agent's address. Member or manager addresses may still be public, so check what address you can lawfully use before filing.
   - An agent in Maricopa or Pima County avoids the Mohave newspaper notice (three publications within 60 days).
   (D-302)
7. **City business license.** $196 new and $140 renewal on the 2026 schedule. The file is still labeled "proposed", so verify with the city. File the home-occupation form too. (D-302)
8. **FinCEN beneficial-ownership (BOI) report.** Not required for a US-formed LLC under the Aug 2026 rule; verify before you skip it. (D-302)
9. **Trademark: now the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision (D-367).** Bring Grok's list to the memo; filing a trademark, if you choose to, is your own filing.
   - Several local businesses use "Hava" (Hava Plumber LLC, Hava Handy Services LLC, Hava Pool LLC, Hava Landscape LLC and others). Homeowners could think Ask Hava is one of them, or the reverse. Ask how much that local confusion matters.
   - Also ask about the HAVA (diet app), HAVAWORKS (pending marketplace filing) and ASKAVA records.
   - Always write "Ask Hava" as one phrase.
   (D-302)
10. **Pilot trades (your call).** Grok's research suggests starting with HVAC, electrical and a licensed handyman, then adding pool when it's warm. The spec's launch list hasn't changed; decide it yourself. (D-301)
11. **A fire-safety desk check** of the new carbon-monoxide, electrical and water lines, alongside the heat text. (D-272, D-273)
12. **PROBLEM reports (your call).** Should a PROBLEM report count as a complaint and go to the business for a reply? It would mean more of your time and affect the 3-in-90 pause. (D-301)
13. **Founding list.** Contact each business twice: a "check your ROC phone and email" reminder about 2 weeks before launch, then the launch notice. Get their OK for both when they join the list.

**Worth a second look**

1. **Night emergencies.** After a homeowner picks "emergency" at night:
   - The call window defaults to "Now".
   - The business has 60 clock minutes to confirm, at any hour.
   - Missed-call texts go at any hour.
   - Before the choice, the homeowner is told how many businesses in that trade take after-hours calls. If none do, they're told so plainly, with "call 911" if anyone feels unwell.
   (D-270, D-271)
2. **Carbon monoxide.** On any CO alarm or symptoms, the text now says to get outside to fresh air and call 911 from outside, because CO has no smell. Gas texts add "Don't flip switches or light anything." Electrical and water problems get their own short lines. (D-272, D-273)
3. **Your phone.** At most two daytime pushes, at 9 a.m. and 3 p.m., and only when something is open:
   - urgent call-backs;
   - urgent HELP messages;
   - safety-word complaints;
   - "texting restored";
   - a license list still failing after a day.

   They never break Do Not Disturb. Safe mode now starts only from alerts that actually reached your phone. The portal keeps your two windows no more than 4 days apart. (D-277, D-278, D-279)
4. **Complaints** need your decision only when a business has 2 in 90 days, or when a safety word appears. Letter-path sign-ups are no longer flagged once the letter's code is entered. (D-280, D-281)
5. **The HELP promise is now exact:** "A person reads HELP messages within 4 days, or within 24 hours if your job is urgent." The HELP reply gives the help email and page, and never the texting number as a phone line. (D-289)
6. **"Away until".** A business can set itself away for up to 4 business hours, so a non-emergency pick waits for it. The pick text now names HOLD. (D-284, D-285)
7. **Refund rules before paying.** Before Confirm, the business now sees the homeowner's call window and the refund rule. A missed-call text that was attempted counts, even if the carrier failed to deliver it. (D-286)
8. **Web-and-email mode** can now run the whole service with no texts at all. A launch setting can start it that way, and every main journey has a test that sends zero texts. (D-297)
9. **Masked calls** use standard programmable voice, never Twilio Proxy (a beta with no service guarantee). (D-296)

**Routine**

- Quote facts:
  - pre-filled from the business's last answers, with a one-tap "Same as last time";
  - earliest visit now includes the time of day;
  - a new "price may change after seeing the job" fact;
  - a free-estimate definition.
  (D-283)
- Homeowner texts:
  - LIST is mentioned in the first-quote text and the HELP reply;
  - "2 SÍ" works;
  - a text pick asks for the call window;
  - "How soon?" has "By a certain day";
  - times show the homeowner's own time zone;
  - TIMES changes the call window;
  - FIRST lets the on-site person be called first;
  - the check-in text is shorter.
  (D-290 to D-295)
- Businesses:
  - charge questions get the charge details in the reply;
  - About-us lines can't say "find us on Google";
  - a staff-linked phone needs the owner's YES;
  - the waitlist says "no priority";
  - a per-job call log.
  (D-287, D-288)
- Privacy policy:
  - says exactly what goes on a job card (no name, phone, email or street);
  - says the picked business gets the first name and address only after it confirms and pays.
  (D-299)
- Banned words:
  - "lead", "leads", "pre-vetted" and "exclusive" are now banned, alongside "vetted" and "concierge";
  - the only exclusivity line allowed is "Only the business you pick gets your contact info.";
  - Grok's suggested "home-help concierge" and "pre-vetted, exclusive intros" pitch lines can't be used.
  (D-300)
- Not adopted: see plan section 3 (D-301).

**New things to test with real people**

- **Homeowners:**
  - At 10 p.m., what do they expect after choosing "emergency"?
  - Do they notice and use LIST?
  - Is the shorter check-in text clear to people over 70?
- **Businesses:**
  - Would they use "Away until"?
  - Is a one-tap "Same as last time" safe for their trade, or do the answers change job to job (interview C22)?

## From the messaging review ("If Twilio is going to be a problem look for other options"), October 28, 2026

You asked to fix everything needed and to look at other options if Twilio could be a problem. Then you added: "we also want email as an option. I'd like the business to choose email, text or both, but if text isn't possible we can do email and then later maybe an app." The research is `/home/claude/hhq/outputs/messaging_options/Messaging_Risk_and_Options.md`.

Its answer: Twilio could be a problem for **texts to businesses**, and switching providers doesn't help, because every US provider goes through the same registry and carrier review. The spec now uses its **Option A, "split by audience"**, with your email change, as D-303 to D-322. Nothing is built, nothing was sent or signed up for, and Gate P and build_hold are unchanged.

**What changes, in short**

- **Homeowners:** no change. They text Ask Hava exactly as before.
- **Businesses get email at launch.** Job cards, picks and reminders come by email. Each email has secure links to the right page on askhava.com. (D-307, D-308)
- **The pick call.** When a homeowner picks a business, Ask Hava also **calls its phone** with a recorded message. That way the 2-hour Confirm window still works for someone on a ladder. (D-310)
- **Email, text or both.** Each business picks one at sign-up and can change it later. Text and "both" appear only after you switch business texting on, and you can switch it on only after Twilio says yes in writing. It then runs on a separate campaign and number. Until then, everyone gets email. (D-303, D-307)
- **The app comes later, if at all.** An installable business app with phone notifications is written down as an optional later phase. It isn't built for launch and blocks nothing. If it's added, "app" becomes a fourth choice next to email and text. (D-307)
- **No homeowner name or address is ever texted to anyone.** The picked business sees them only on askhava.com and in email. (D-306)
- **The campaign wording is fixed.** It used to say businesses send no messages on the campaign, while the spec texted them from the same number. Now it's true, and it adds "Businesses get no texts on this number; they are notified by email." (D-304)

**To decide, ask or do (the spec already works without each one)**

1. **Send the Twilio question** at the top of this file. Send the Telnyx one only if Twilio's answer is unclear. Sign as "Casey Solomon, Ask Hava (LLC being formed)" *(now "Ask Hava (LLC being formed)", no personal name, D-424)*. This reverses the earlier "don't ask Twilio first" choice (D-088). (D-305)
2. **Email setup at the account checkpoint.** Set up the askhava.com email records (SPF, DKIM, DMARC) with the email provider (Resend), so business emails don't land in spam. (D-318, D-322)
3. **No longer needed:** this asked whether the sign-up checkbox covered recorded pick calls. There are no business calls now (D-344), and legal questions go to the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision. (D-312, D-322, D-367)
4. **Later, your call:**
   - whether to ask for business texting at all;
   - whether to build the app.

   Email plus the pick call covers everything without either. (D-322)

**Worth a second look**

1. **Every old text command now has an email link** to a page on askhava.com:
   - Quote and Confirm;
   - Hold for 2 more hours;
   - Away until;
   - Pause and Resume, and Booked for a number of days;
   - Link this phone, and Approve a phone;
   - Ask about a charge.

   The same team roles apply, and Confirm still needs the business to be signed in. The Hold link works once, for that pick only. Replying to an email never does anything, because email senders can be faked. A reply is read as a question, like an unclear text. (D-309)
2. **The pick call** says: "This is Ask Hava LLC. You were picked for job 1042. Check your email or askhava.com to confirm by 2 p.m. Press 1 to hear this again. Press 2 for 2 more hours."
   - It goes to the owner's phone, and to "Confirm and billing" team phones that turn it on.
   - A second call goes with the 60-minute reminder.
   - It never names the homeowner, the address or the fee.
   - Quiet hours apply, except for emergency jobs as before.

   (D-310)
3. **The 2-hour Confirm window** now counts from when the pick notice goes out (email, call and any text together), not from when a text was delivered. (D-310)
4. **Verified email.** A business must confirm its email address before it's activated. If its emails bounce, the portal shows a warning and you see it in the weekly digest. The pick calls keep going. (D-312)
5. **Your own alerts** used to be texts. Now they come by email to an alert address that the owner guide sets to notify you on your phone. A critical safety alert also calls your phone from the Ask Hava number. The owner guide tells you to let that number through Do Not Disturb, so safety alerts still break through. (D-314)
6. **STOP from a business phone** now stops texts and pick calls to that phone. The business stays active on email, and the owner is emailed how to turn calls back on. (D-311)
7. **If Twilio refuses the homeowner campaign,** the fallback is a toll-free number for homeowner texts only, with your go. It's never used to get around a suspension. Until then, the site runs in web-and-email mode. (D-315)

**Routine**

- Codes (pick, identity, sign-in) go only through Twilio Verify, which needs no campaign. (D-313)
- "Affiliate" (outside the required privacy sentence) and "partner" are now banned words too. By default, the business page says "Job requests come by email, and we call you when a homeowner picks you. We don't text businesses." (D-316)
- Accessibility covers the email links, the pages they open and the pick call. Your Gate B VoiceOver script adds confirming from a pick email. (D-317)
- New security rules for business emails and address changes, plus new rows in the threat model. (D-318)
- New alerts in your portal (never pushed to your phone) if business emails bounce or pick calls fail. (D-319)
- Two new build tasks (T147 and T148) build the email notices and the links and pick call. (D-320)
- Not adopted now:
  - the app at launch;
  - switching providers;
  - a short code;
  - RCS;
  - WhatsApp;
  - Apple Messages;
  - a native app.

  (D-321)

**New things to test with real people**

- **Businesses:**
  - Is email fast enough for job cards, or do they miss them during the workday?
  - Do they notice the pick call, and is "press 2 for more time" clear?
  - Would they pay attention to texts more than email, if business texting is approved later?

## From fix round 9 ("Ok fix everything we need to"), October 28, 2026

You asked to fix everything the round-9 simulations found and to do whatever research the changes need. The plan is `/home/claude/hhq/outputs/sim_v9/Fix_Round_9_Plan.md`, and its changes are in the spec as D-323 to D-343. The order used was: safety, then the business email frictions, then homeowners. The owner-angle round-9 simulation was still running, so its results come in a later round. The frictions came from AI-simulated people, not real ones. Nothing is built, nothing was bought, sent or signed, and Gate P and build_hold are unchanged. Business texting stays off until Twilio says yes in writing.

**To decide, ask or buy (the spec already works without each one)**

1. **Superseded by fix round 10 (no business calls, D-344) and round 11 (the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision, D-367).** Kept for the record: business automated calls never needed a lawyer switch. The safety voice call to homeowners is the only call behind one. So the new calls go on the same footing as the pick call, and the question already on your list (D-322) now covers all of them:
   - recorded pick calls;
   - the new **emergency-job calls**, including at night to businesses that ticked after-hours. These have their own optional, unticked box that says "Not required to join.";
   - the **test call** at activation;
   - the **account call** when a business's emails stop working.

   Also ask whether you may phone a homeowner yourself, live, during a texting suspension. The owner guide would add that step only if the lawyer says yes.
   (D-323, D-334, D-335, D-343)
2. **Branded caller ID (costs money, your call).** Registered caller name (CNAM) or Twilio's branded calling for the Ask Hava number. Without it, the "Save as Ask Hava" contact card still shows the name on phones that saved it. (D-334, D-343)
3. **Inbox placement test, before the first sign-up.** Send the real card, pick and verification emails from the production sending address to test inboxes you own: Gmail, Outlook.com, Yahoo and iCloud. Add a Microsoft 365 business inbox only if you already have one. Note whether each one lands in the inbox, a tab such as Promotions, or Spam. Use free accounts only, and no real business addresses. (D-343)
4. **Launch week.** Walk each founding business through the new "Did the sample card arrive in your inbox?" step in person. (D-328)
5. **When to build the app with phone alerts (your call).** Suggested trigger: build it first after launch if, in the first 60 days, more than 25% of job cards to active businesses end without a quote, or more than 3 of the first 10 businesses say they missed emails. The new missed-card numbers supply the data. (D-331, D-343)
6. **The pitch file** (`/home/claude/hhq/outputs/gtm/Ask_Hava_GoToMarket_Plan_REVIEWED.md`, outside the repo) still says:
   - "no bidding wars";
   - "a text-based quote service";
   - "check back next week".

   Use the business page's line instead: "Job requests come by email, and we call you when a homeowner picks you. We don't text businesses." When someone asks "Can I get jobs by text?", the honest answer is "Not yet; you get an email and a phone call." (D-343)
7. **Fire and gas desk check.** Add these to the review:
   - the new smoke-alarm line;
   - the "Has your gas company checked it?" question;
   - the wider keyword list.

   Also ask 10 or more people, in English and Spanish, how they'd text about a gas leak, a burst pipe, a CO alarm and a dead AC, and check each phrase against the list. (D-325, D-326)

**Worth a second look**

1. **Emergency job cards no longer rely on email alone.** For a job the homeowner marked as an emergency:
   - The email subject starts "Ask Hava: EMERGENCY".
   - Ask Hava also places one recorded call: "This is Ask Hava LLC. New emergency HVAC job in Lake Havasu City, job 1042. The homeowner chose emergency. Check your email or askhava.com to quote."
   - At night only businesses that take after-hours calls get the email and the call.
   - A business can tick "after-hours emergencies" only while at least one of its phones has these calls turned on.

   (D-323)
2. **More safety words are caught**, in English and Spanish:
   - gas leaks and hissing gas lines ("huele a gas", "fuga de gas");
   - burst or broken pipes ("se reventó la tubería");
   - "detector going off" and "CO is beeping";
   - fire and flames;
   - electric shocks;
   - headaches and "dolor de cabeza".

   A sounding alarm gets the get-outside lines. A detector that only chirps is a low battery and isn't treated as an alarm. After SAFE on a gas problem, one question asks whether the gas company has checked it, and the card shows the answer. (D-325, D-326)
3. **Emergency picks.**
   - The 30-minute reminder also calls.
   - "You can choose another quote" now appears only when there is one.
   - A pick made just before 8 p.m. of a business without after-hours calls warns the homeowner.
   - With a single after-hours business, the night count now reads "1 HVAC business ... takes".
   - The 60-minute "no quote yet" text now also goes in the daytime.

   (D-324, D-327)
4. **Missed card emails.**
   - At sign-up, a sample card email asks "Did it arrive in your inbox?" and shows how to fix Gmail, Outlook, Yahoo or iPhone Mail.
   - Each person can add a backup email address.
   - A daily "Your job requests still open" email goes out (5 p.m. by default, and it can be switched off).
   - A monthly note goes out only when at least half of a business's cards ended without a quote.
   - The 24-hour quote window still counts from when the card is sent. Counting from when the email is "opened" can't be measured honestly: Apple Mail opens tracking pixels on its own, and mail scanners open links.

   (D-328 to D-332)
5. **Fewer sign-ins.**
   - The Quote link in a card email now opens the quote form without signing in. It's tied to one person and one job and ends with the card's window.
   - Confirm from your own pick email now needs only a phone code.
   - Opening a link never does anything by itself; you always press a button on the page. This stops office mail scanners from using links up or triggering a Hold.
   - A "This inbox is shared" switch asks for a phone code on every Confirm.

   (D-333)
6. **The pick call.**
   - It comes from the Ask Hava number.
   - Sign-up offers a "Save as Ask Hava" contact card and places a test call.
   - Setup asks who should get pick calls and emergency-job calls.
   - The call names the trade.
   - If a business's only email starts bouncing or is marked as spam, one call tells the owner.

   (D-334, D-335)
7. **The HELP line** now reads: "Casey, the local owner, reads HELP messages twice a week, and within 24 hours if your job is urgent." It replaces "A person reads HELP messages within 4 days". Your actual deadlines don't change: your two weekly windows already sit at most 4 days apart. (D-337)

**Routine**

- Each job page shows businesses a notice log: what was sent and when, whether their mail server accepted it, and how each call went. It shows no opens or clicks. If all of a pick's emails bounced and its call failed, the business gets one extra business hour. (D-332)
- Refund decisions now say why. Public business names are screened like the "About us" line. (D-336)
- Homeowner texts:
  - the first-quote text puts "Reply LIST" before the link;
  - homeowners who chose email are told the business will email them;
  - "Today" jobs are told the first quote can take a few hours;
  - a trade with only 1 or 2 businesses says so.

  (D-324, D-338 to D-340)
- Two new build tasks: T149 (email reliability) and T150 (business calls and link hardening). (D-341)
- Not adopted: see plan section 3 (D-342):
  - counting the quote window from first open, or extending it;
  - email open tracking;
  - "Reply CALL ME";
  - a weekly Away schedule;
  - owner approval of staff Confirms;
  - water keywords without the SAFE step;
  - a deadline time-of-day question;
  - a 7-day trade-open reminder.

**New things to test with real people**

- **Businesses:**
  - When do you see a supplier email (C27)?
  - Would you answer an automated call from an unknown number, and would you save it (C28)?
  - Spanish-first owners: who reads your business email (C29)?
  - Office managers: does IT quarantine new senders, and who should get pick calls (C30)?
  - Text versus email card on a job site (C31).
- **Homeowners:**
  - "Twice a week" versus "within 4 days": which feels more trustworthy?
  - At 10 p.m., what would you do after the "no quote yet" text?

## From fix round 10 ("No calls to businesses" and the HELP notification), October 28, 2026

You said at 07:20: "No calls to businesses. We need to set up a help function that sends me a notification so I can fix it. No name attached." The plan is `/home/claude/hhq/outputs/sim_v10/Fix_Round_10_Plan.md`, and the changes are in the spec as D-344 to D-355. Two research reports from today (ChatGPT and Grok, round 2) fed the safety and email parts. Nothing is built, nothing was bought, sent or signed, and Gate P and build_hold are unchanged. Business texting stays off until Twilio says yes in writing.

**To decide, ask or buy (the spec already works without each one)**

1. **The TCPA question is smaller now, and goes to the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision (D-367).** Ask Hava never phones a business, so the questions about pick calls, emergency-job calls, test calls and account calls are gone. Two questions are left:
   - the homeowner safety voice call (stays off; its switch needs a recorded attorney approval);
   - whether you may phone a homeowner yourself during a texting outage.

   (D-344, D-355)
2. **Branded caller ID is withdrawn.** There are no business calls left to brand. (D-355)
3. **Verify the safety phone numbers before launch.** They now live in one file with their sources:
   - UniSource's 24-hour gas and electric emergency number. It's marked "verify before launch", and the texts leave it out until you confirm it.
   - Lake Havasu City's water and sewer number and its after-hours dispatch number. The texts use them only as "if you're on city water", because not every Havasu address is on city water.

   The numbers themselves are in the plan, section 2.5. They stay out of the repository for now because the privacy scanner rejects any real phone number; the build task that adds the file also adds an exact allowance for those numbers only.
   - 211 Arizona, live help 9 a.m. to 7 p.m. Its funding was reported through early 2027 (KJZZ, July 14, 2026), so re-check it by January 15, 2027.

   Also ask the city how it wants homeowners told to shut off their own main valve, and where the city's side of the pipe ends. (D-350, D-355)
4. **Can you keep "within 2 days"?** HELP messages now reach your phone right away, so the promise changed from "twice a week" to "The Ask Hava owner gets HELP messages right away and replies within 2 days, or within 24 hours if your job is urgent." If 2 days is too tight, change the setting back to 4 and the text follows. (D-348)
5. **Set your phone to notify on the alert address.** HELP notifications use the same alert email as your other alerts. They never break Do Not Disturb. (D-348)
6. **The email provider's free plan.** Resend's free plan allows 100 emails a day and 3,000 a month. You get a portal alert at 80% of either. Upgrading costs money, so it's your call when it comes. (D-351)
7. **The pitch file** (`/home/claude/hhq/outputs/gtm/Ask_Hava_GoToMarket_Plan_REVIEWED.md`) says "we call you when a homeowner picks you". Use the business page's line instead: "Job requests and picks come by email. We don't text or call businesses." (D-355)
8. **Trademark (now the AI legal-research memo (in progress, `/home/claude/hhq/outputs/legal/`) + your decision, D-367).** Add Hav-A-Handyman LLC and Hava-Guy Handyman to the list of local "Hava" names. (D-352, D-355)
9. **Two ideas from the Grok report. Your call; neither is adopted.**
   - **A "call and leave a message" way for homeowners to start a request.** It would help people who don't text, but someone has to listen to the messages, and that's your time. Today a call to the number gets a recorded "we work by text" greeting.
   - **Keeping an askhava.com/seniors page.** A plain page for older homeowners: how it works, "we never ask for your card", "you only get texts about your own request". It would be marketing-free, but it's one more page to keep current.

   (D-354, D-355)

**Worth a second look**

1. **No calls to businesses, anywhere.** These are all gone:
   - the pick call and its "press 2 for 2 more hours";
   - the emergency-job call;
   - the test call at sign-up;
   - the call when a business's emails stop working.

   The sign-up checkbox now says "Ask Hava never places recorded or automated calls to you." What stays:
   - calls between a homeowner and the business they picked, through the masked number (person to person);
   - a code read out by phone, but only when the person taps "Call me with the code" on the screen;
   - the alert call to your own phone.

   The contact card stays only as "Ask Hava homeowner calls", listing the masked numbers, so a business recognizes a homeowner calling back. (D-344)
2. **Confirm now works by email alone.**
   - A business has **4 business hours** to confirm a pick (was 2, because the call is gone).
   - It gets a reminder after 1 hour and a "Last reminder" 1 hour before the end, at its main and backup addresses.
   - The daily "still open" email also lists picks waiting to be confirmed.
   - "Hold for 2 more hours" (by the email link) and "Away" are unchanged.
   - The homeowner is told the real end time: "<Business> gets your pick by email and has until 2 p.m. to confirm. You can still choose another quote before then."
   - If the pick runs out, the homeowner gets the other quotes in one text and can reply "2 YES" to pick again at once.

   (D-345)
3. **Emergencies without calls.**
   - Emergency cards and picks have an "EMERGENCY" subject line.
   - At night they go only to people who turned on "Emergency emails at any hour".
   - A business counts as "takes after-hours calls" only after someone who can confirm sends themselves a test emergency email and answers "Yes, my phone alerted me".
   - The homeowner is told the request goes "by email marked EMERGENCY".
   - The 60-minute window, the "no quote yet" text and the 911 lines stay.

   (D-346)
4. **HELP reaches you.**
   - After HELP, four common questions get an automatic answer first: where are my quotes, how do I close this, does it cost anything, and is this a person.
   - Anything else sends you one notification right away, with the job, its status and a link to a page where you can fix things or reply.
   - More messages within an hour join the same notification.
   - After 10 notifications in a day, the rest wait for your 9 a.m. or 3 p.m. summary.
   - Businesses get a "Get help" form on every portal page, and "Ask about a charge" now notifies you the same way.

   (D-348)
5. **No name attached.** Every text, email and page now says "the Ask Hava owner", never your name:
   - the "Who runs Ask Hava" block is "Ask Hava is run by its local owner, who lives in Havasu", with no name or photo;
   - the help page asks "Is Ask Hava a person?" (never "Hava" alone);
   - a wording check fails the build if a personal name or a bare "Hava" shows up.

   (D-349, D-352)
6. **Safety texts use the local numbers and official wording.**
   - Gas, CO and electrical lines follow UniSource and CPSC wording.
   - The heat text says a fan alone isn't enough above 90°F inside, and brings back 211 with its hours. It never names a cooling center or says one is open.
   - The water text asks about your shutoff only "if you know where it is and can reach it safely".

   Add these to the fire and gas desk check. (D-350)

**Routine**

- Emails come from "Ask Hava" <jobs@notify.askhava.com>, with replies going to the monitored help address. The email setup starts DMARC at "report only" and tightens it before the first real business email. Open and click tracking is off. No logo certificate and no dedicated IP. (D-351)
- Opening any emailed link, for homeowners too, never does anything by itself. Pressing the button twice acts once. (D-351)
- The last sign-up step asks businesses to "reply OK, star this email and add us to your contacts", with pictures for each mail app. Gmail only alerts for its Primary tab. (D-352)
- From day one, the app records how long it takes from card email sent, to the business first opening its own link, to its quote. You'll see weekly medians on the health page. No tracking pixels are used. (D-347)
- The FAQ says "Ask Hava isn't connected to any business with "Hava" in its name." Spanish copy never says "leads". (D-352)
- Two new build tasks: T151 (HELP notifications) and T152 (the safety contacts file). T148 and T150 are retitled because the calls are gone. (D-353)

**New things to test with real people**

- Businesses: is 4 business hours to confirm by email fair? Did the test emergency email make your phone buzz?
- Homeowners: does "replies within 2 days" feel trustworthy? Is the lapse text with the other quotes clear?

## From fix round 11 ("Ask Hava is not a contractor"), October 28, 2026

You said at 08:01: "Ask Hava is not a contractor. All we are doing is taking the quotes from contractors and relaying that information to the customers. We are not subcontracting them..." The plan is `/home/claude/hhq/outputs/sim_v10/Fix_Round_11_Plan.md`, and the changes are in the spec as D-356 to D-370. Nothing is built, nothing was bought, sent or signed, and Gate P and build_hold are unchanged.

**The statement, everywhere (D-356)**

- **Site, help page, homeowner terms, privacy policy, quote page:** "Ask Hava is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly."
- **First text (inside the consent text):** "Ask Hava LLC is a local quote service in Lake Havasu City, not a contractor. We pass your request to local businesses, and you hire the one you choose directly." *(Shortened Oct 28, D-419: "Ask Hava is not a contractor; you hire the business you pick directly.")*
- **Every job card, the business page, sign-up and business terms:** "Ask Hava is not a contractor. It passes along this request and the homeowner's choice. If the homeowner picks you, they hire you directly; Ask Hava doesn't direct, schedule, supervise or pay for the work."
- **The pick review step:** "You hire the business directly. Ask Hava isn't part of your agreement with it."

Spanish versions are drafts for a native speaker to check.

**To decide, ask or send (the spec already works without each one)**

1. **Send Stripe this question before you take real payments.** Nothing has been sent. Payments now work one way only: the business presses "Confirm and pay" on its pick page, and Stripe charges the card right then, with the business there. Saving a card is optional. Ask Hava never charges a card in the background. Homeowner details go out only after the payment succeeds. (D-365)

   > **Subject:** Prelaunch eligibility review: fixed introduction fee paid by local businesses
   >
   > Hello Stripe Support,
   >
   > Ask Hava LLC (being formed in Arizona), Lake Havasu City, Arizona. Business description: "Quote-request service for homeowners. The business the homeowner chooses pays a set introduction fee." We'd like to confirm our model is eligible for Stripe before we accept payments.
   >
   > Homeowners send us a repair or service request by text or web chat, free. We pass the request, without their contact details, to independent local businesses by email. Businesses that want the job send us their own quote, and we show the homeowner every quote unchanged, in the order received, with no ranking. The homeowner picks one business. That business then opens a secure page that shows the job number and our fee, and presses "Confirm and pay". Only then do we charge our own fixed introduction fee: $25 for jobs under $500, $75 for $500 to $1,500, or $199 over $1,500 (ongoing services count four months, capped at $75). The charge happens on that page with the business present; a business may optionally save its card for next time, and we never charge a saved card in the background. Only after the payment succeeds do we give that one business the homeowner's first name and job address; never the homeowner's phone number.
   >
   > We are not a contractor. We don't perform, schedule, supervise, price or guarantee any work. The homeowner and the business make their own agreement, and the homeowner pays the business directly. We never collect money from homeowners or pay businesses.
   >
   > Could you confirm:
   >
   > 1. Is this fixed-fee introduction model eligible for Stripe, or does it need a restricted-business review or extra approval?
   > 2. Is it fine to use Stripe Elements with PaymentIntents confirmed on-session from that page, with an optional saved card (SetupIntent or setup for future use) that is only ever charged when the business presses the button again?
   > 3. Which business description, merchant category, documents or terms should we provide before going live?
   > 4. Optional for businesses: may a business tick "Auto-confirm and pay if picked" on one quote, with a separate saved-card authorization naming that quote's fee, so we charge that fee off-session the moment the homeowner picks it? If the charge fails or needs authentication, the business confirms on-session as usual. What mandate wording and setup (for example a SetupIntent with usage off_session) do you require?
   >
   > Thank you,
   > Ask Hava LLC

2. **Verify the water numbers before launch.** The burst-pipe text now lists the providers, "it's on your water bill": Lake Havasu City (and its after-hours number), EPCOR (24 hours) and Havasu Heights (after hours). It also says to use your own shutoff only if you know where it is and can reach it safely, not to use the water company's meter as a shutoff (Havasu Heights asks this), and to call 911 if anyone is in danger. Each number is marked "verify before launch", and the texts leave it out until you confirm it. The digits are in the plan, section 7, not in the repository: as in round 10, the privacy scanner rejects real phone numbers, and the build task that adds the file adds an exact allowance for those numbers only. Check UniSource and 211 (from round 10) at the same time. (D-364)
3. **Your name on the LLC record.** The site, texts and emails never name you; where trust needs it they say "Ask Hava LLC, a Lake Havasu City business". But Arizona LLC filings list members or managers by name (A.R.S. 29-3201), so the state record can show your name. Decide the filing setup (statutory agent, mailing address, member or manager) knowing that. The research's Part 3 has the details. (D-366)
4. **"No calls of any kind" to businesses.** Done: Ask Hava never calls a business, not even to read a code. A business whose record phone is a landline gets its code by email or a mailed letter. Sign-in and Confirm codes go by text, or by email to someone with no phone that gets texts. One thing stays, unless you say otherwise: **the masked calls between a homeowner and the business they chose.** Those are the two people calling each other on a masked number, not Ask Hava calling, and the refund for an unreachable homeowner counts those call attempts. (D-366)
5. **Homeowners can ask for their code by phone.** A homeowner gets a voice call reading the code only if they tap "Call me with the code instead" on the screen. (D-366)
6. **The 4-business-hour Confirm window on urgent jobs.** A pick at 8:10 p.m. waits until the next morning. The homeowner is now told the end time before picking, and on an urgent job they're offered "Switch to emergency (60-minute confirm)" when a business takes night emergencies. A shorter window for businesses on urgent jobs is your call (the business simulation should weigh in). (D-363, D-370)
7. **Native-speaker review** of the new Spanish statements, with the other Spanish templates. (D-356)
8. **The pitch file** (`/home/claude/hhq/outputs/gtm/Ask_Hava_GoToMarket_Plan_REVIEWED.md`, outside the repository, not changed) fails the new phrase list in two places. Suggested fixes:
   - H14: "Already used a business through Ask Hava? ... Repeat work never goes through us." → "Already hired a business you chose on Ask Hava? Next time, call them directly."
   - The yard-sign card: "Quotes through Ask Hava" → "Chosen on Ask Hava".

   Also fix round 10's line ("we call you when a homeowner picks you"). (D-359, D-360)

**Worth a second look**

1. **Business terms say it plainly (D-357).** "Businesses on Ask Hava are independent. Ask Hava never directs, controls, schedules, supervises, inspects, warrants or pays for your work, never sets or changes your prices, and never negotiates for you or the homeowner. There is no subcontract, employment, agency, partnership or joint venture between you and Ask Hava. ... The introduction fee pays only for the introduction service: a fixed amount by job size ($25, $75 or $199), never a percentage or share of the job's price, and it doesn't depend on whether the work is done, finished or paid for."
2. **Quotes are shown exactly as the business wrote them (D-358).** The texts used to say "per month" for every ongoing service, which turned a weekly price into Ask Hava's own monthly number. Now they show "$40 per visit, weekly" as the business said it. The monthly number is only used to work out the fee.
3. **Words that are gone (D-359):** "You were picked" (now "A homeowner chose your quote"), "Booked until" (now "Busy until"), "connected through Ask Hava", "takes after-hours calls" (it's email; now "gets emergency requests at night"). The help answer about cost now says "The business you pick pays Ask Hava a fixed introduction fee. You pay the business directly for the work."
4. **The build now enforces it (D-360).** One list of banned phrases ("our pros", "our network", "your contractor", "we'll send a plumber", "book", "hire through us", "through Ask Hava", "service provider", "we found you", "assigned", "subcontract", "guaranteed", "our price", and Spanish ones). The spec check, the category check and the app's wording scan all fail on any of them.
5. **Safety text fixes (D-361).**
   - Gas: "If you smell gas or hear gas hissing, leave now" (it said "hear a leak", which told people with a burst pipe to leave).
   - A smoke detector that chirps once a minute gets "usually needs a new battery", with the 911 line only if it's sounding a loud alarm. "Beeping" alone gets asked "chirp or loud alarm?".
   - Propane points to "your propane supplier", not UniSource.
   - The heat text leaves out 211 when 211 is closed (7 p.m. to 9 a.m.).

   Add these to the fire and gas desk check.
6. **Night emergency emails must be tested with Do Not Disturb or Sleep on (D-362).** The test asks "Did your phone alert you with Do Not Disturb or Sleep on?", lasts 90 days, then asks again. A business that misses 2 night emergency cards in a row stops being counted for night emergencies until it re-tests.

**Routine**

- Payments: one "Confirm and pay" button, no background charges, no automatic retries, details released once after the payment succeeds, Stripe's receipt plus ours, and an evidence record for each charge. (D-365)
- The test for each change is listed in D-368; the build tasks that own them are updated and their prompts regenerated.
- The professional-services stance is at the top of this file. (D-367)

## From fix round 12 ("Go ahead and fix everything that needs to be fixed"), October 28, 2026

Your words, 10:14: "Go ahead and fix everything that needs to be fixed. Just don't run any simulations right now." No simulation was run. This round put the legal memos' must-fix items into the plan (status report section 5A and Memo 4's "Must change before launch" list). For your own decisions (section 5B), only the cautious defaults went in; everything else is listed below with the memos' leans. The plan is `/home/claude/hhq/outputs/legal/Fix_Round_12_Plan.md`. Decisions D-371 to D-388.

**What changed, in short**

1. **One consent text, one HELP reply, one help page (D-371).** The first text keeps "not a contractor" and now says "the business you choose pays Ask Hava a set fee of $25 to $199, by quote size" (not "a small fee") and "Reply OK to agree to the Terms (askhava.com/terms) and to get automated texts about your request." Every reply-time promise says "usually". The help page no longer says "a real person reviews anything flagged", and the site no longer says "Safety texts go out at any hour"; both now say to call 911 and not to rely on Ask Hava in an emergency. The English first text is 5 text segments; the Spanish one is 13 (accents force the costlier encoding). Budget for it. *(Replaced Oct 28, D-419: the first text no longer asks for OK or carries the fee line; it is 2 segments in each language.)*
2. **Opt-outs, ready for the FCC rule of November 25, 2026 (D-372).** A "stop" by text, by email, on the help form, with the portal's texts-off switch, or one you record from a call or conversation all go on one stop list at once. The STOP confirmation is a bare confirmation. Twilio's setting that treats "YES" as re-subscribe gets switched off (you do that when you set up Twilio; the checklist says so).
3. **AI quote summaries are off at launch (D-373).** Homeowners see only the business's own words. The AI is described one way everywhere, and the privacy policy says "No AI reads your messages today" until the zero-retention agreement is signed. Business quote text is scrubbed before any AI call.
4. **Ask Hava never texts or calls a business to recruit it (D-374).** Arizona's do-not-call law covers texts. Recruit by posts, the website, email and in person. Recruiting emails carry the LLC's postal address and a way to stop them.
5. **Homeowner terms (D-375):** liability limited to $100, not $0, with exceptions for gross negligence and intentional misconduct, and no release of injury claims. "Reply OK" and the "By choosing" step are electronic signatures under Arizona's electronic-transactions law. The terms line sits right beside the choose button with a three-line summary. *(Replaced Oct 28, D-420 and D-421: picking is the only acceptance, and only "By picking, you agree to the Terms" sits beside the Pick button; the $100 cap stays in the terms under "Limit of liability".)*
6. **Pest control is off** until the Arizona Department of Agriculture answers in writing; **home inspections for a sale, purchase or refinance are declined**; **no warranties of any kind (D-376).**
7. **One honest description everywhere (D-377):** "a quote-request service; the business the homeowner chooses pays Ask Hava a set introduction fee." "Connect you with" and "referral network" now fail the build's wording check.
8. **The fee is never called a "license" or "data access" (D-378).** It pays for the introduction service. This matters for the sales-tax question.
9. **Accessibility page:** text, email or the help form, no phone promise (D-379).
10. **Stronger pick nudges, still no calls (D-380):** a "send a sample pick" test for everyone who can confirm, with Do Not Disturb or Sleep on; a reminder every business hour with the Hold link in each; up to two open-cards emails a day, with a waiting pick first in the subject.
11. **Email limit (D-381):** you get a phone alert at 70% of the free plan's 100-a-day limit; above 90%, only the non-urgent emails wait until the next day; no email is ever dropped.
12. **Smaller fixes:** Arizona towns only unless reviewed (D-382); photo location data stripped at upload (D-383); under-18 messages stopped politely (D-385); every email has the LLC postal address and a "Manage email notices" link (D-385); the gas card field now reads "Homeowner says gas company checked" (D-385).

**Your decisions (the spec works without each one; nothing was sent, filed or bought) (D-388)**

1. **Arbitration and class-action waiver for homeowners.** It would shield the one risk insurance usually excludes (texting lawsuits), but "Reply OK" as a contract is untested (since Oct 28 there is no reply OK; the Terms are accepted at the pick, D-420) and mass arbitration can cost more than it saves. **Memo 4's lean:** if you add it, a short, separate disputes line at the pick step, small claims allowed, Ask Hava pays the filing fees, plus a batching clause for mass filings. The draft homeowner terms (next update) will carry it as an optional section, switched off.
2. **Regulator letters** to the contractor board (ROC), the Department of Agriculture (pest control) and the Department of Revenue (ADOR). **Lean:** yes to the ADOR ruling; the others only if you want certainty. Pest control stays off until the Department of Agriculture answers, so that letter is what would turn it on.
3. **Sales tax (TPT):** Path A, a free private ruling request to ADOR plus setting aside 7.6% of each fee until it answers, or Path B, a $17 license and filing returns. **Memo 4: do one of them before the first fee, not neither.** Memo 3 leans to Path A.
4. **Trademark timing and wording:** file "ASK HAVA" in Class 35 now as intent-to-use ($500) or right after launch ($350). **Lean:** after launch unless launch is far off. Pick an ID Manual description without "referral" or "matching" if an accurate one exists (D-377); if none fits, accept that risk knowingly.
5. **Pilot trades. Lean:** HVAC, electrical, licensed handyman, then pool when it's warm.
6. **Insurance. Lean:** get at least a quote for tech E&O with cyber, bound before the first introduction; describe the texting and the AI accurately on the application (a wrong answer can void the policy). Assume texting lawsuits are not covered.
7. **Which outside-employment law covers your job.** Memo 3 assumed an Arizona public employer; Memo 4 says confirm that first, then get written approval either way.
8. **PICK-026** (telling losing businesses whether the picked quote was lower, about the same or higher): keep as is or drop. Memo 1: never expand it.
9. **The safety voice call's gate:** keep the attorney approval, or replace it with Memo 2's six conditions plus your own recorded decision. It stays off either way until you ask.
10. **Email plan upgrade:** buy the paid plan (Resend Pro, about $20 a month when researched; check the price) when the 70% alert starts arriving, before about month 7.
11. **Optional:** a "call and leave a message" option for homeowners who don't text; keeping the askhava.com seniors page.

**Fix the pitch by hand (D-386).** The pitch isn't in this repository: `/home/claude/hhq/outputs/gtm/Ask_Hava_GoToMarket_Plan_REVIEWED.md`. Exact replacements:

- **Line 159 (the walk-in):** replace "No monthly fee, no bidding wars, nobody can pay to rank higher." with "No monthly fee. You quote once. No bidding rounds, no paid placement." Replace "Your first win is free if you join in the first 90 days after launch. Can I leave this card and check back next week?" with "Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens. Can I add you to the founding list so we can sign you up together in launch week?" Optionally add, before the fee sentence: "Ask Hava is a quote-request service; the business the homeowner chooses pays Ask Hava a set introduction fee."
- **Line 194 (the card):** replace "- No bidding wars. No paid rankings." with "- You quote once. No bidding rounds, no paid placement." Add a line: "- The homeowner sees every quote and picks one business: you."
- **Line 195:** replace "- First win free in the first 90 days after launch." with "- Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens."
- **Line 218 (pest):** keep "Not at launch." and replace the rest with "Ask Hava doesn't take pest control requests until the state Department of Agriculture confirms how its rules apply." (This replaces the round-11 suggestion, which assumed pest operators could sign up; they can't while pest control is off.)
- **Line 312 (H6):** replace "No paid rankings, no bidding wars." with "No paid rankings, no bidding rounds."
- **Line 391 (B2):** replace "No bidding wars. No paid rankings." with "You quote once. No bidding rounds, no paid placement."
- **Never in any post, card or conversation:** "connect you with", "referral", "leads", "vetted", "best", "#1", "top-rated", "exclusive", "concierge", or anything about pest control. And never text or call a business to recruit it (D-374).
- The other round-11 items (the 4-month line "capped at $75" on lines 129, 177 and 398; the free-win line on lines 180, 234, 235, 416 and 559) still apply.

**Worth a second look**

1. **The consent text is long:** 5 segments in English, 13 in Spanish. *(Resolved Oct 28, D-419: 2 segments each.)* Every part is there for a legal reason (D-371). If cost matters later, the first thing to drop would be "Msg frequency varies by request" only if carriers stop requiring it; don't drop anything now.
2. **"Usually replies within 2 days"** is softer than before. That's deliberate: a promise you can't always keep is the main consumer-fraud risk the memos found. The away setting still changes it automatically.
3. **Home inspections** now take only general condition checks. Most inspection requests are for a purchase, so this category will be small. Switching it off entirely is the other option; say so if you'd rather.
4. **Reminders every business hour** mean up to 3 reminder emails per pick. The sim said businesses missed picks because reminders were too few and too quiet; if real businesses find this too much, it's one setting.

**Routine**

- The FCC rule's text and date were checked by the memos against the Federal Register (91 FR 67214, effective November 25, 2026), and that check is now recorded in CON-032 (D-372).
- The phone steps for Do Not Disturb and Sleep (iPhone VIP alerts, Gmail label notifications) are checked on real phones in T1 before they're written into the app (D-380).
- New wording checks: "connect you with" and "referral network/service" fail the spec and catalog checks; the catalog check fails if pest control is switched on without a logged written answer, if home inspections take a sale-related job, or if any category mentions a warranty (D-376, D-377).

**New things to test with real people**

- Whether the "send a sample pick" test with Do Not Disturb on actually makes picks reach businesses at the counter or on a job.
- Whether homeowners read "a set fee of $25 to $199, by quote size" as reassuring or off-putting.

## Legal document drafts, October 28, 2026

Status report item 13: the documents are drafted, in `docs/legal/` (D-389). Each starts with "Draft prepared with AI research; not reviewed by a lawyer." None is published.

- **Homeowner terms** (`homeowner-terms.md`): what Ask Hava is, how it works, your agreement is with the business, what we check, not an emergency service, electronic signatures, no warranties, the $100 limit, Arizona law and Mohave County courts with small claims. The arbitration section is there but marked **OPTIONAL and OFF**, with Memo 4's safeguards, for your decision.
- **Business terms** (`business-terms.md`): independence and the fixed introduction fee (TERMS-026), joining, quotes, picks and Confirm, the fee schedule, the card authorization for the one-step Confirm and pay, every refund rule as coded, the homeowner's details as part of the introduction (never a "license" or "data access"), no passing the job or details to another business, non-discrimination, indemnity, complaints and pauses.
- **Privacy policy** (`privacy-policy.md`): who sees what and when (a table), the AI wording for now and for later, retention, opt-outs by every channel, breach notice by email or text, no sale of lists, phone numbers or texting consent.
- **SMS terms** (`sms-terms.md`), **business email notice terms** (`business-email-notices.md`) and the **accessibility statement** (`accessibility-statement.md`).
- **Written information security program** and **incident response plan** (internal; the "GLBA-light" paperwork Memo 2 recommends).

A new check (`scripts/check_legal_docs.py`) fails the build if a draft's key promises stop matching the spec word for word, or if any banned wording appears.

**For you (D-390)**

1. Read the eight drafts.
2. Fill in the bracketed items: the LLC mailing address (P.O. box or registered agent), the effective date, and the business data retention days.
3. Decide arbitration: turn the optional section on (a spec change to TERMS-002) or delete it.
4. Spanish versions come after the English is settled, then native-speaker review.
5. Publishing waits for your go.

## From fix round 13 ("compose all of the fixes we need"), October 28, 2026

Your words, 10:53: "compose all of the fixes we need, and then put together a list of where we're at and what we need to do before we start building." No simulation, persona pass or rehearsal was run. **The one to-do list is now `docs/PREBUILD.md`** (D-416); this section only lists what changed and what's yours.

**What changed, in short (D-391 to D-415)**

1. **License matching (D-392):** a license map covers dual (CR-), general (B, B-3, KB-1, KB-2), R-61 and R-62, pool (B-5, B-6, KA-5, KA-6) and subclassification licenses, from the ROC's own class rules. Commercial-only licenses are told why they get no home jobs.
2. **Business setup (D-393):** the checklist arrives pre-ticked from the license; the owner unticks what he doesn't do and answers towns, largest job, recurring work and after-hours.
3. **Expert intake (D-394, D-395):** 3 to 6 questions per trade (boats, RVs, pools and vacation homes included), a "Here's what we'll send" check before cards go out, and a monthly accuracy report.
4. **Pilot cut (D-396):** only the launch-open trades take requests, each once it has 2 businesses; a pilot scorecard page.
5. **Honest counts (D-397), short consent texts (D-398), quote types and $25 site visits (D-399), backup choice (D-400), auto-confirm after Stripe says yes and the push web app (D-401), voice guide (D-406), request and job numbering (D-407), money set-aside (D-410), safety numbers checked by the build (D-411), caller ID steps (D-413).**
6. **The Twilio question** no longer mentions a pick call (D-391). **The Stripe question** uses the one honest description, says details go out only after payment, and asks about auto-confirm (D-408). Both are above in this file.
7. **The pitch file** (outside the repo) was fixed: "Text Ask Hava", no "bidding wars", no phone help line, email-only picks, a pest answer and "How will I know I've been picked?" (D-405).

**Defaults pending your OK (each is one setting):** pilot trades (B2); pest control for Department licensees only (B3); sale and refinance inspections with no fee (B4); AI on scrubbed text once the provider's terms are recorded (B5); backup choice, auto-confirm after Stripe's yes and the push app (B6); $25 site visits, never above $75 (B7); fees unchanged (B8); no arbitration (B9); no owner name online plus record links (B12); keep PICK-026 (B14); safety call off (B15); short consent texts (B16). (D-414) *(B16 replaced Oct 28 by the 2-segment first reply with no reply OK, D-419.)*

**Still open:** Gate P (B1), sales tax path (B10), trademark timing (B11), insurance (B13), Spanish review (B17). Recommended answers are in `docs/PREBUILD.md` section 4.

**Dropped (D-417): no letter goes to the Department of Agriculture.** Pest businesses attest to their license at sign-up and cards say it isn't independently verified. The old draft is kept below for reference only.

> **Subject:** Question about a quote-request service and pest-management licensing
>
> Hello. I'm starting Ask Hava, a quote-request service in Lake Havasu City. A homeowner asks for quotes; we pass the request, without contact details, to businesses that hold a current Department pest-management business license; the businesses send their own quotes; the homeowner picks one and hires that business directly. The business the homeowner chooses pays Ask Hava a set introduction fee. Ask Hava applies no pesticide, inspects nothing, writes no estimates, and runs no pest-control advertising; the license number of each business is shown with its quote.
>
> Does relaying licensed businesses' quotes this way require Ask Hava to hold a pest-management business license under A.R.S. 3-3615? If it does, we will stop taking pest-control requests.
>
> Thank you,
> Casey, Ask Hava (LLC being formed)

**Desk research results (D-404):** no ROC class names garage or overhead doors, so garage doors stays off; the city's solid-waste chapter (8.04) couldn't be read online, so junk removal stays off until the city clerk answers whether a private business may haul junk for pay.

## Consent by texting in ("their reaching out is their consent"), October 28, 2026

You said: "I think if they text us, that's implied that they want to talk to us... So I think their reaching out is their consent." Done in one pull request, decisions D-419 to D-428. Nothing was simulated.

1. **No "Reply OK" step anymore (D-419).** A homeowner's first text, or starting a web chat, is the opt-in for texts about their own request. Our first reply answers and moves straight on, with the disclosures carriers need: "Ask Hava: Got it. Next, a few quick questions. Ask Hava is not a contractor; you hire the business you pick directly. Automated texts about your request. Msg frequency varies. Msg & data rates may apply. Reply STOP to opt out, HELP for help. Terms: askhava.com/terms Privacy: askhava.com/privacy" (2 text segments). The emergency check still runs first on every message. The "Here's what we'll send" summary now says it goes out in 2 hours on its own, so nothing waits for a reply there either.
2. **The Terms are accepted when the homeowner picks (D-420).** Next to the Pick button: "By picking, you agree to the Terms", with a link. We log the time, the terms version and the request number.
3. **The $100 cap isn't shown on the pick page (D-421).** It stays in the Terms, section 10, under "Limit of liability".
4. **One question after the request goes out (D-422):** "How should we send quote updates? 1) Text 2) Email 3) Both." Text if they don't answer. Email asks for the address once and never shares it with businesses. Every update links to the private quote page.
5. **Stopping texts is unchanged (D-423):** the first reply already says STOP; one stop list for text, email and the page.
6. **Twilio question shortened (D-424):** it's at the top of this file and in `send_drafts/Twilio_question.md`. Signed "Ask Hava (LLC being formed)".
7. **Your answers today:** trademark skipped for now (D-425); insurance after the business is fully working (D-426); Spanish: launch in English, with the Spanish safety texts on and checked by ChatGPT and Grok translating them back, and full Spanish after a paid review of about $100 (D-427). Sales tax (B10) stays open.

## From fix round 14 ("as well packaged as possible"), October 28, 2026

Your four answers (photos now, AI later; she OKs sharing at the pick; the tax ruling on the later list; the fire-truck list only) and "Do everything that you recommend" are in D-429 to D-449. The plan is `docs/handoff/rework-plan.md`. Nothing was sent anywhere, no simulation was run, and nothing is built.

**What changed, in short**
- The homeowner gets pro-level questions per job type, photos, design pictures and (for design jobs, once you switch it on) a labeled concept image; she approves the real job card before it goes; texts are short and link to her page, which holds the quotes, license numbers and Google and Yelp links (D-430 to D-435, D-438).
- One "call 911" text, for gas, a CO alarm, smoke or fire, a sparking or burning outlet or panel, and a downed power line. No heat, water, health or utility-number advice anywhere. The safety-numbers file and its verify task are gone (D-436).
- Own-or-rent and the landlord text are gone (D-437). No call window, no lockbox question, no scheduling (D-440).
- Quotes line up: one format per job type; site-visit fees only on repairs that need a look; notes screened; "Can't take it" for businesses; edit or withdraw before a pick (D-441, D-442, D-446).
- Fee wording is "introduction fee", never "lead"; the homeowner ticks "Share my first name and the job address" at the pick (D-443).

**Sales tax (ChatGPT report, AI research, not tax advice)**
- Best answer: the introduction fee is probably not subject to Arizona TPT (about 80% confidence), because it pays for an introduction, not for a product, software or data. The two real risks are the state calling it a sale of customer data (ADOR ruling LR 21-003; *ADP v. ADOR*, 2023) and the city calling it advertising.
- The set-aside is now **8.6%**, not 7.6%: Arizona 5.6% plus Mohave County 1.0% (October 1, 2026 table) plus Lake Havasu City 2.0% (D-444).
- On the company-setup list: ask ADOR for a private taxpayer ruling (A.R.S. 42-2101) after the LLC exists and before real money builds up. A ruling binds the state and, under the city tax code, the city too. Don't take a TPT license just in case.
- Keep the introduction fee separate from anything like paid placement or software subscriptions, if those ever exist.

**Owner time, re-estimated without a simulation (G11, D-446)**
These are assumptions to check in the pilot, not measurements. At 60 requests over 8 to 12 weeks (about 6 a week) and about 3 paid introductions a week:
| What | Per week (assumed) | Minutes each | Minutes a week |
|---|---|---|---|
| HELP messages (about 1 in 5 requests, plus businesses) | 2 | 5 | 10 |
| Flagged sign-ups (early weeks) | 2 | 10 | 20 |
| Not-covered emails (read, note for recruiting) | 3 | 2 | 6 |
| Weekly digest and scorecard | 1 | 10 | 10 |
| Refund or charge questions | 0.5 | 10 | 5 |
| **Total** | | | **about 50** |
That is roughly 15 to 20 minutes per paid introduction, inside the 20-minute go line but close to it in the first weeks, when sign-ups are heaviest. The HELP promises (2 days, 24 hours if urgent) stay as they are.

**Still yours, unchanged:** Gate P, the Twilio question (updated: it now mentions AI-worded questions, photos by MMS and "agrees to share"), the Stripe question, and the pilot steps in `docs/PREBUILD.md`.

## The look: dark plaster and brass (D-451, October 28)

You picked the darker plaster and brass homepage. It is now written down in `docs/design/DESIGN_SPEC.md`, so every page the build makes looks the same: dark plaster walls for headlines and menus, cream paper for quotes and forms, one brushed-brass button per step. Four mock-ups in `docs/design/mockups/` show the home page on a phone and a computer, her quote page and the pick step. Every color pair was measured for readability (all pass WCAG AA). Nothing for you to do; if you later get real close-up photos of plaster and brass (with permission), they can replace the generated textures.

## No AI smell (D-452, October 28)

You noticed the mock-up wording sounded like AI. The build now checks for that three ways:
- **A list** of words and habits that give AI away (`docs/ai_smell.yaml`): "seamless," "elevate," "peace of mind," "seasoned pro," "side by side," slogans in threes, "not just X but Y," dashes, exclamation marks, emoji, and design habits like color gradients and sticker-style badges.
- **An automatic scan** (`scripts/check_ai_smell.py`) that runs on every change. Any hit fails the build, and the fix is always a rewrite.
- **A cold read.** For every task that writes words people see, a second AI reads only the finished words aloud, as the homeowner or business owner would, and flags anything that doesn't sound like a local person talking to a neighbour.

The home page mock-ups were rewritten that way. "Text us the job. Local businesses quote. You pick." is now "Get local quotes by text." The paragraph under it now says what actually happens.

## Built in Rust (D-453, October 28)

You chose Rust for the whole server, with the server building the pages. What changed in the plan:
- **The stack:** Rust replaces Python for everything that runs Ask Hava. Pages are still plain HTML built on the server, so they work with JavaScript off. A little TypeScript handles small extras in the browser.
- **What the compiler now guarantees:** a homeowner's address can only be released with a "proof of payment" that only the payments part of the code can create, and a test proves nothing else can fake one. Every job and pick status has to be handled everywhere, or the code won't build. And each part of the app can only call the parts below it.
- **From your directive:** two more security tests. Changing a price or ID in the browser changes nothing, and no secret or contact detail ever appears in a page, script or web address.
- **What stays Python:** the build tools, the fake Twilio, Stripe and email services used for testing, and the twin. None of it runs in the live service. The fake services now answer over the network, so the real Rust code talks to them exactly as it will talk to Twilio and Stripe.
- **Checked here:** a trial Rust project with the chosen versions built cleanly. It blocked a planted script on a page, refused to compile a faked payment proof, and applied a database update added later even when it carried a lower number.

Every build task's files were re-pointed to the Rust layout, and three new tasks were added (169 in total): the fake services answering over the network, the Rust test folders, and the automatic checks for Rust and the browser tests. An independent reviewer checked the whole change, and every problem it found was fixed. Nothing for you to do.

## Customer details encrypted end to end (D-454, October 28)

You asked for customer details to be encrypted on the way to the business and everywhere we keep them. Most of that was already in the plan: every name, phone number, email and address sits in a locked vault, encrypted field by field; every read is logged; backups are encrypted; business sign-in is per person with a code on a new device. What changed:
- **No details in email any more.** The business you're picked by gets "Job 1042 is confirmed. Sign in to see the homeowner's details." The name and address appear only after they sign in to their Ask Hava account. Email isn't encrypted end to end and gets forwarded, so the details stay off it.
- **Photos encrypted before they're stored.** The storage bucket only ever holds scrambled photos, and the app hands each one out itself, behind a short-lived link.
- **Pages with details aren't saved** by phones or browsers, and carry no outside scripts. No web address, email, text or alert ever carries a homeowner's details.
- **The privacy policy says it plainly:** texts and ordinary email aren't encrypted end to end, so share sensitive details on askhava.com.

At the account checkpoint you'll confirm two things: the host encrypts the database and its backups (Render says so; Railway needs a written yes), and the Claude account has zero data retention switched on. An outside key service (AWS or Google, about $1 a month for the key) is an option to decide there, together with Railway or Render. It isn't needed to launch.

One thing this can't do: a deleted job's details stay inside encrypted backups until those backups expire. The privacy policy already allows for that. Nothing for you to do now.

## Fix round 15: the Hormozi, Martell and Koerner review (D-455 to D-467, October 28)

You said "do what you recommend". What changed:
- **Prove it by hand first.** Before you reply `approved to build`, run the 4 to 6 week hand-run test in `docs/pilot/hand-run-test.md`: two free web forms, one inbox, one sheet, no fees, no texts. It answers whether homeowners send jobs, whether businesses quote by email, and whether a picked business says the introduction was worth the fee. The build stays held at Gate P until then.
- **All service businesses open,** as you asked. Posts push one or two trades that fit the season, so those get several quotes a job.
- **Recruiting is mostly self-serve:** your own hand-written Facebook group posts, each saying you run Ask Hava, plus a few visits. Still no texts or calls to businesses.
- **The scorecard counts what matters for the goal:** requests a week, where people came from, paid introductions against 15, 50 and 115 a month, what's left from each fee, where intake loses people, and your recruiting minutes. About 50 paid introductions a month is the $20,000 a year pace in Havasu; $50,000 needs Bullhead City and Kingman too.
- **Faster and shorter for homeowners:** the town is asked right after the coverage line, the card goes out after 30 minutes instead of 2 hours, the "text, email or both" question is gone, and one text says when all the quotes are in.
- **Better first days for businesses:** open jobs on the welcome screen, the sample pick test at their first real card, a reason asked when they leave.
- **Fees:** amounts stay $25, $75 and $199 for now; the test asks whether $25 or $35 would have been worth it. Early joiners were locked for 6 months instead of 12 (since dropped: no price lock, D-1494). Ask Hava may refund any charge at its own choice.
- **Proof:** homeowners can tick a box to let their words show on askhava.com; the home page shows real numbers once 20 requests have gone out.
- **Cut:** the AI receptionist plan and the Ruby answering service. Fixed costs stay near $150 a month or less.

Held for one re-plan pass after the test, so the plan changes once on real numbers: the scope cut (team members, the monthly fee limit, the live license lookup, the full restore replay, the switched-off features) and the fee level. Your before-build list is `docs/PREBUILD.md` section 3.

## Fix round 16: ChatGPT's stress test of the hand-run test (D-468, October 28)

ChatGPT found the test's weak spot: a business saying "it would have been worth $25" isn't the same as paying $25. What changed in `docs/pilot/hand-run-test.md`:
- **Real money in weeks 4 to 6.** In the trades you push, a picked business pays the real fee by payment link before getting the homeowner's details. No free first win during the test. Gate P needs at least 5 different businesses to have paid.
- **The LLC, EIN and Stripe start now,** with the test, so the paid weeks can happen.
- **Honest demand.** Jobs from people you know are marked Seeded and used for practice; only Organic requests (strangers who found Ask Hava) count as demand. Partner requests (property managers, hosts, realtors) are their own channel.
- **Choice, not just a reply.** The scorecard looks at requests with 2 or more quotes, the slowest quarter of response times, and businesses that actually quote, not just sign up.
- **Does Ask Hava work, or do you?** Weeks 1 to 3 you may nudge businesses; weeks 4 to 6 you don't, and the two are compared. Every nudge is logged.
- **Your time** is counted per request, and should settle near 5 hours a week.
- **A winter test.** The result says "winter Havasu, in these trades", not the whole year.
- **Privacy.** Homeowner details are deleted from the sheet and inbox 90 days after the test.

In the build: the scorecard adds the same measures, the crowding flag shows quotes per win, and the home page waits for 50 requests before showing any numbers. All trades stay open, as you decided; the pushed trades are the ones judged.

## Dry run with fake businesses (D-469, October 28)

You wanted everything proven before going live. Two new files:
- **`docs/pilot/hand-run-tracker.xlsx`**: the test's spreadsheet, ready to upload to Google Sheets. Blue cells are yours to type; everything else fills in, including the scorecard with green, amber and red lines. It comes loaded with fake businesses, homeowners, quotes and payments so you can see it working; one step clears them.
- **`docs/pilot/dry-run.md`**: a 90-minute rehearsal. Your personal Gmail plays every fake business and homeowner with "+" addresses, and Stripe's test mode takes fake card payments. Six scenarios cover sign-ups, a pick and payment, a too-big handyman quote, a late quote, a job nobody covers, a homeowner who doesn't pick, and a business that won't pay.

The software build already has its own fake test setup (stand-in Twilio, Stripe and email, plus the twin), so this rehearses the hand-run test only.

## ChatGPT's legal research (D-470, October 28)

Bottom line: no law found blocks the paid test, as long as Ask Hava stays a neutral introduction service. A fixed introduction fee is likely lawful in Arizona, but nothing settles it outright; sales tax on the fee is likely not owed, but also unsettled. What changed:
- **Before the paid weeks** (playbook section 9, checklist item 8a): a one-page **paid-pilot terms** (`docs/pilot/paid-pilot-terms.md`) that every business accepts on a form before it gets a paid-week card; a short **pilot privacy notice** (`docs/pilot/pilot-privacy-notice.md`) linked from the request form, describing only what the test really uses; an unsubscribe footer with a postal address on every job card; the **Lake Havasu City business license** by week 4 at the latest; refund wording that fits email-only contact; and permit-heavy work going only to licensed businesses, with no splitting of a project to fit the handyman limit.
- **Before launch:** starting a web chat is no longer by itself consent to texts; typing a mobile number and its code is. The privacy policy's breach line now follows the law. The business terms say any tax owed is included. The security program now explains how the FTC Safeguards Rule applies and lists where data lives.

Your call, when you're ready: ask Arizona's Department of Revenue for a private ruling on whether the fee is taxable (the report's advice), or keep researching it yourself as you'd planned. Until then, 8.6% of every fee is set aside.

## Making sure the code comes out right (D-472, October 28)

Every change the build makes must pass three automatic checks before it can join the main code: Ci (tests, strict code rules, security and privacy scans), Twin (the independent rule checker) and Ally (accessibility). GitHub enforces this; nobody, including the build, can skip it. Each change also gets a separate reviewer that sees only the change and the spec, and two full fresh audits come near the end.

I ran the build runner's rehearsal (fake GitHub, fake workers, the real task list) and checked when each safety check switches on. Three fixes:
- **Coverage checking now starts before the money code is written.** It was scheduled about halfway through, after the fee code and after the 95% floors were set, so those floors would have gone unchecked for a while.
- **The deliberate-bug tests now run every night.** They break the 4-month rule, the fee tiers and the license filter on purpose and make sure the tests catch it. Before, they were checked once and never again.
- **Answering "no" to "May Ask Hava text your own phone?" no longer freezes the build.** Before, only "yes" let it continue. A new small task fixes that.

With the fixes, the rehearsal reaches "Finished" with only your planned stops, and a task that keeps failing holds up only the tasks that need it.

## Code that a new AI can pick up cold (D-473, October 28)

You asked for the code to be documented well enough that an AI that has never seen it can understand and change it. The plan already kept the architecture and decision files current with every change, but nothing required the code itself to be explained, and nothing tested it. Now:
- **A guide in every part of the code.** Each of the 19 modules (fees, texting, privacy and so on) has its own short guide file: what it does, which rules it enforces, what must never break and which test guards it, and step-by-step recipes for common changes. Claude Code reads it on its own when it works in that folder.
- **Comments everywhere they help.** Every code file starts with a note on what it does and which rules it implements; every function others use has a description; every rule in the code names its requirement number, so searching "FEE-039" finds the spec, the code and the test together.
- **Enforced, not hoped for.** A new automatic check fails the build if any of this is missing, the same way a failing test does.
- **A start-here map** for the whole project, with the common changes (prices, trades, texts, settings, legal pages) and the files each one touches.
- **A real test at the end.** Before the build is called finished, a fresh AI session with no history makes three real changes (a fee limit, a new job type, a reworded text) using only the docs, and writes down every place it had to guess. Each gap gets fixed before "Finished".

## Getting to "confident" before the build (D-476, D-477, October 28)

You asked what the project needs before I'm fully confident. Two things had never been tested, so I tested them.
- **The Rust build itself.** The switch to Rust came after the build runner's rehearsal, so no build session or GitHub check had ever compiled the code. A throwaway test branch with a small piece of the real setup, at the exact pinned versions, passed every GitHub check: formatting, the strict lint, the server build, tests against a real database, the security audit (no vulnerabilities) and the license check. It also caught three problems, now fixed: the "smoke test" every build step runs first was never written down; the project's ignore list let Rust's build folder be committed and scanned (I made that exact mistake on the test branch myself); and the documentation check from earlier today would have failed the very first real build task.
- **The spec contradicting itself.** After many rounds of fixes, a fresh reviewer read all 646 requirements and found 16 real contradictions, plus 11 smaller wording mismatches. The important ones: free picks (repeat customers, sale inspections) couldn't release the homeowner's details; a forwarded quote link could be used to get a pick code by email; AI was both banned from and allowed to trigger the 911 text; a "job type not certain" card could reach a license that doesn't cover the job; and photos on job cards clashed with the privacy rules. Each was settled by the later decision and fixed everywhere it appeared, including the legal drafts.

One thing for you: the test branch, `claude/spike-rust-ci`, couldn't be deleted from here. It's harmless, but you can delete it on GitHub (Branches, then the trash icon).

## The twin's intake fixes (T005, D-517, October 30)

- **The six "business left out" warnings are gone.** The twin now keeps the words that name the job after the homeowner answers the trade question, repeats the numbered options when it asks again, offers up to three trades, and keeps any job type the homeowner's words name that needs a different license, asking "Which fits best?" when they do. The run that showed the six warnings now shows none, and the 535 waivers for those causes are removed.
- **What's left is listed one by one.** Most remaining items are the simulated homeowner deliberately answering a question wrongly (which the homeowner's own answer decides). Another 185 come from one rare event the simulation now happens to reach: the simulated owner approving a fake business in review (a 1-in-200 chance). That is not an intake problem; the next twin step (T006) looks at it first, because it is about licenses and contact details.

## The twin's other failures, each traced (T006, D-525, October 30)

- **Money and contact details first.** The twin found four real gaps in its own rules, now fixed: a business whose license ran out in the minute between pressing Confirm and the payment still got the homeowner's details (now it gets nothing and its fee is refunded); a business charged while texting was down never got the details and kept paying (now refunded after 72 hours); a homeowner who closed the job after the business tried calling cancelled the business's "couldn't reach them" refund (now still decided at 96 hours); and replying "1 YES" could choose the wrong business if a quote had dropped out of the list since it was sent (now the number means the quote as listed).
- **Texting rules.** Someone who had opted out and then texted HELP got no answer (now they get the HELP reply); a person who never replied OK and texted again a day or more later heard nothing (now their request goes ahead, with their first message kept and no second welcome text, since no reply is ever needed); and a late second answer opened a duplicate job (now it joins the open job when it comes within 2 hours of that job's own last message, as the 2-hour rule says).
- **What can't be prevented is written down.** The rest come from things no rule can stop: the simulated owner approving a fake business in review despite the mailed code (1 in 200), a photo all three checks missed, and the days when the texting provider has suspended the number and the homeowner gave no email and doesn't answer the owner's calls. These stay listed one by one, each naming D-525.
- **One open question for the build, not for you.** When texting is down and a business has already paid and seen the homeowner's details on its job page, the twin refunds it after 72 hours because the confirmation text never went. That conflicts with the rule that the fee isn't refunded once the introduction is made. The app's own build settles it (count the job page as the introduction, or hold the details until the text goes), and the twin follows.

## Why the build stopped after T007, and how it restarts on its own (D-551, October 30)

- **What happened.** The stage-1 cleanup task (T008) looked over stage 1 and found nothing to clean, so it handed in no changes. GitHub won't open a pull request with nothing in it, and the runner was waiting for one, so every hourly run stopped at the same place.
- **The fix.** A cleanup task that finds nothing to change now counts as finished straight away. Any other task that hands in nothing has failed that try and gets the normal retries. The stuck T008 sorts itself out on the next run; nobody edits the build's records by hand.
- **Leaving stage 1.** Stage 1's finish line includes the stand-ins answering over the web, which is T167's job, and T167 was set to run after the cleanup. So the cleanup now waits only for the proof, and lets the rest of stage 1 (T167, T170) go ahead. Once those are merged and the next nightly test run on `main` passes with them in it, the runner records the proof itself from that run and stage 2 starts. Nothing is recorded that the tests didn't show.

## Why T167's retry would have failed the same way, and what changed (D-582, October 30)

- **What happened.** T167's pull request failed the secret scan in `Ci`: the scanner mistook two harmless test arguments for passwords. Its log said only "leaks found: 2", the runner passed the retry just "Ci: failure", and the local smoke test doesn't run the scanner, so the next try had nothing to go on.
- **The fix.** The scanner now names the rule, file and line of each finding (the value itself stays hidden). When a check fails, the runner tells the retry which step failed and adds the last few lines of that step's log, kept short and with no settings or keys in it. The smoke test runs the same scan when the scanner is installed, and the runner's Actions job now installs it, so a worker catches this before handing in.
- **Nothing for you to do.** No check got weaker; the scanner and its pinned version are the same as before.

## The wall between modules is now tested (T175, D-595 to D-597, October 30)

- **What it does.** A new test reads every part of the code and fails if a part reaches up to a part it should not, skips the shared safety settings, adds an unapproved library, or names the "release contact details" key outside the three places allowed to hold it. It reads the allowed-calls table from the build's own file, not from the written description, so the two can't drift apart quietly.
- **Money and duplicates.** Only the payments part may talk to the card processor, and every adapter action that sends or charges something must carry a repeat-proof key, so a retry never sends or charges twice.
- **Nothing for you to do.** These are build rules; no customer sees them.

## The app checks its own settings before it starts (T011, D-688, D-689, October 30)

- **What it does.** When the website or the background worker starts, it reads its settings and stops at once if one is missing, misspelled, a live payment key in the test site (or a test key in the live site), or an account that belongs to the other site. Error messages name the setting, never its value.
- **Logs.** Every log line is one tidy line that Railway can read, carrying a request number and the page pattern (such as `/q/{token}`), never the full web address, a phone number or an email. Error reports to Sentry have personal details stripped first.
- **Business hours.** Timers count only 8 a.m. to 8 p.m. Arizona time, every day of the week.
- **Nothing for you to do now.** At the account checkpoint each Railway site gets a short list of its own account names (Twilio, Stripe, Resend, storage bucket); the deploy notes will say exactly what to paste.

## The database has two separate keys (T012, D-698 to D-700, October 30)

- **What it does.** The app's database now has two logins: one that sets up the tables when a new version ships, and one the website and worker use every day. The everyday login can add records and read them, but it cannot change or erase the money and history records, and it owns nothing it could rewrite. A test checks this on every change.
- **Two people editing one job.** When two changes to the same job arrive at once, the second waits, sees the job has already moved on, and changes nothing.
- **Nothing for you to do now.** At the account checkpoint the deploy notes will say how to run the one-time setup script on each Railway database and which two passwords to paste.

## A test-only remote control that cannot ship (T020, D-739 to D-741, October 30)

- **What it does.** The automated website tests can now fast-forward the app's clock (to test timers such as reminders) and read the texts the fake phone carrier "received". That remote control is only built into test copies of the app; the copy that runs the real site does not contain it at all, and every remote-control address there answers "page not found".
- **Locked even in tests.** A test copy accepts remote-control requests only with a long random password made fresh for each test run, and it refuses to start the remote control on the Railway test or live sites.
- **Nothing for you to do.** This is build plumbing; no customer sees it.
- **Follow-up for the build checks (D-739, D-742).** The automatic checks on every change (`Ci`) still run these remote-control tests only in the shipped form of the app. A later build-system task should add one line to `Ci` that also runs them in the test form (`cargo test -p askhava-security --test control_router_absent --features askhava-core/test-control`); until then they run when someone runs that command by hand.

## Homeowner contact details are locked in a vault (T022, D-749 to D-751, October 30)

- **What it does.** Every homeowner's name, phone, email, street address and on-site contact is now stored scrambled, each piece on its own, under a key that is kept apart from the database password. Someone who copied the whole database would see only scrambled bytes, and a scrambled value moved to another person's record will not unscramble.
- **Who can look.** Only the parts of the app that need a detail can read it, and only the pieces they need: texting and email, the call connector, the release to a paid business (which never includes the homeowner's phone), the homeowner's own page and your owner pages. Every read is written to the record log with who read it and why.
- **An alarm for unusual reading.** If any part of the app reads contact details at more than three times its usual hourly rate, or tries to read for a reason that is not on the list, you get a High alert. The hourly check is built; a later task switches on its hourly run.
- **Changing the key.** The key can be replaced without downtime: old and new keys both work while the app moves every record over, and phone lookups keep working throughout.
- **Nothing for you to do now.** At the account checkpoint the deploy notes will say how to make the two vault keys and where to keep the sealed paper copy.

## Check the phone area-code table before going live (T027, D-765, October 30)

- **What it does.** Texts and business emails go only between 8 a.m. and 8 p.m. in Arizona and in the zone of the person's phone area code. A number whose area code is not in our table is never texted.
- **What to check.** The table was written from memory of the public plan. Before Gate C, compare `app/messaging/area_codes.json` with the official NANPA area-code list (new codes such as 382, 683, 327, 861, 357 and 728 were left out because the zone was not certain, so those numbers are refused), and check codes that span time zones (928, 850, 208, 541 and the other split codes in D-765). A missing code only means no text; a wrong zone could mean a text at a bad hour.

## Names, numbers and emails are cut before any AI sees a message (T023, D-800 to D-802, October 30)

- **What it does.** Before any message or business quote goes to the AI, plain code removes names people give ("I'm Steve", "me llamo Ana", "Thanks, Steve"), phone numbers however they are written (with dashes, spelled out, in Spanish, in odd digit styles), emails (also "steve at gmail dot com"), social handles, web addresses, street numbers and gate codes. A name given earlier in the chat is removed from later messages too. On a test set of 228 tricky English and Spanish messages it catches every contact detail; the build fails if that drops below 99%.
- **Possible over-cutting.** After "I'm" or "it's", an unusual word may be cut ("it's flooding" loses "flooding"). That costs the AI a word, never a homeowner's privacy.
- **Emails.** Inbound email is accepted only with the email provider's signature. A sender whose email fails the standard sender checks can only unsubscribe, never act on a job or change details.
- **One gap for the plan.** Saving the raw message text in its locked store needs a database table that no task builds yet; the runner has the note (D-801).

## Links and IDs cannot be guessed, and a vendor message counts once (T014, D-815 to D-817, D-819, October 30)

- **What it does.** Every job card, quote, pick and quote-page link gets an ID made from a secret key plus what it is about, so nobody can guess one, and a rebuild from backups gives the same IDs. A quote-page link also mixes in a random value saved with the job, so one link can be replaced or switched off without touching anything else; an old or switched-off link shows "not found". When Stripe, Twilio or another service sends the same notice twice (or 100 times), only the first one does anything.
- **One gap for the plan.** The random value behind each link is saved in the database but not yet copied to the off-site record, because that record has no slot for it yet; the runner has the note (D-817).
- **If the secret key is ever changed.** IDs already made keep their old value; only new records get IDs under the new key, and a rebuild from backups uses whichever key was in force when each record was made, so old keys are kept until nothing made under them can be rebuilt (D-819).

## How the app asks the AI, and what it refuses back (T024, D-810 to D-813, October 30)

- **What it does.** The AI only ever gets the already-cleaned message, wrapped so it is read as data, never as orders, and it has no tools: it can only fill in fixed boxes (trade, job type, language and a few yes/no flags). Anything that does not fit those boxes, or names a trade that is switched off, is thrown away and the plain no-AI path runs instead.
- **Limits you can change in settings.** Each AI call gets 20 seconds; the app stops calling the AI after 2,000 calls in one Arizona day and alerts you once; a rejected key or a spending limit also alerts you once a day.
- **Words it will not send.** Any AI-written question or card holding a carrier-banned word (sex, hate, alcohol, guns, tobacco, cannabis and drugs, English and Spanish), a link, or too many characters is replaced by the fixed wording. Everyday trade words like "weed", "nail gun" and "wine fridge" are deliberately not on the list (D-813).
- **Two notes for the plan.** The AI connector does not yet pass back the "try again in N seconds" signal, so for now the app treats every rate-limit as a spending problem and alerts you (D-810); and the practice AI uses trade names that do not match the catalog yet (D-812).

## The AI stays off in the live app until you switch it on (T025, D-841 to D-843, October 30)

- **What it does.** In the live app no message goes to the AI until either the zero-retention agreement is signed or you turn on "AI on scrubbed text". With it off, requests are sorted by keyword rules and the fixed questions, and nothing is sent to the AI at all.
- **What the switch needs first.** The switch won't turn on until the account checklist holds the AI provider's terms: the link, the date you checked them, that they don't train on what we send, how long they keep it, how long they may keep text their safety systems flag, and a monthly spend limit set in their Console at no more than 3 times the expected AI cost. The privacy policy in force that day must also carry the matching AI sentence. If a later policy version drops that sentence, the AI stops the day it takes effect.
- **What gets kept.** For each AI reading the database keeps only the confidence numbers and yes/no flags; the trade and job type go to the outside record copy. The weekly summary gets counts only.
- **One note for the plan.** Until the owner page for the checklist is built, those records are entered directly in the database (D-841).

## A text is never sent twice, and past customers are left alone (T028, D-846 to D-850, October 30)

- **What it does.** Every text waits in one outbox with a tag made from what it is about (which message, which job, which person), never from a phone number. If the app crashes just after the texting service took a text, the retry carries the same tag, so the service sends it only once.
- **Past customers.** Ask Hava never texts someone whose request is finished unless she has written to Ask Hava since then.
- **Business phones.** Each business's main and staff phones are kept only in a scrambled form that can be matched but not read, so an incoming text can be tied to its business.
- **One note for the plan.** For now the code that queues a text tells the outbox whether the person's request is still open and when she last wrote; the later inbox task should take that over (D-846).
- **Phone numbers and message text.** A homeowner's number is looked up in the locked contact store at the moment of sending, never handed in by other code, and the text of a message is wiped from the outbox once it has gone (D-849, D-850).
- **Check with Twilio before going live.** Two things rely on Twilio sending a text only once when it gets the same tag twice: the retry after the app crashed just after Twilio took the text, and two workers sending the same text at once. That needs confirming with Twilio before Gate C; if Twilio doesn't honour the tag, the crash retry could send a text twice and needs another guard (D-847).

## STOP means stop, in English or Spanish (T029, D-866 to D-870, October 31)

- **What it does.** A text that is only STOP, QUIT, END, CANCEL, UNSUBSCRIBE, OPT OUT or the Spanish PARAR, ALTO, CANCELAR or BAJA, in any capitals, or a message like "please stop texting me" or "dejen de escribirme", puts that number on one do-not-text list at once. "Can stop by at 3" or "please cancel my request" doesn't.
- **One confirmation, never two.** Twilio sends the confirmation for its own words; Ask Hava sends it only for the ones Twilio doesn't catch (like "opt out" with a space, or a sentence). If it can't go within 5 minutes, it never goes. If texting is paused, the opt-out is still recorded and the confirmation goes by email instead.
- **Nothing after.** After an opt-out the only texts that can reach that number are the one confirmation and the HELP reply, until the person texts START exactly as Twilio recognizes it (START or UNSTOP on its own); "Yes" or "Start." with a period doesn't count, because Twilio keeps its block for those too (D-870). If they write again, with or without another STOP, and mention something like gas, you get a critical alert.
- **Every way in, one list.** The same list will take opt-outs from email, the help form, the portal switch and requests you record; the app checks it before every text, even if Twilio hasn't blocked the number. A text Twilio refuses because the person opted out (error 21610) is never tried again.
- **One note for the plan.** Adding a new opt-out word now means changing it in three places together: the app, the Twilio settings file and the live Twilio Advanced Opt-Out, so they never disagree (D-868).

## The first reply to a new request (T038, D-907 to D-909, October 31)

- **What a new homeowner gets first.** The first text back to any new request is the consent text, word for word: "Got it. Next, a few quick questions." plus the not-a-contractor line, the automated-texts, frequency, rates and STOP/HELP lines and the Terms and Privacy links. No "Reply OK", no fee line. If the first message mentions gas, smoke, fire, a CO alarm or a downed power line, the 911 text goes first and the consent text right after it.
- **Only once.** The consent text goes once per request, even if the same message arrives twice or two texts arrive at the same moment. A text that is only STOP or HELP never gets it; HELP first, then a request, gets the HELP reply and then the consent text.
- **Spanish.** It goes in Spanish only when the first message reads as Spanish and you have turned Spanish conversations on; until then everyone gets English.
- **"Is this a real person?"** That reply gets "Ask Hava is a local service. Our texts are automated. The Ask Hava owner gets HELP messages right away and usually replies within 2 days, or within 24 hours if your job is urgent." before the next question. The "2 days" and "24 hours" are the spec's fixed words; if you change the HELP reply times in settings, this line does not follow them (D-907).
- **Two new Spanish drafts** wait for the native-speaker review: the "who is this" line and the consent text with the recorded-call sentence, which only goes once the safety voice call is switched on (it is off).

## How a business account moves between statuses (T041, D-953 to D-955, October 31)

- **Six statuses.** A business is pending, active, paused (always with a reason), waitlist, needs review or removed.
- **Activation.** A sign-up goes active by itself only with its identity code and its license or city-list match and nothing flagged. Anything flagged waits in needs review for you, and your approval still needs the code and the match. A removed business stays removed.
- **Insurance.** What a business says about insurance is only stored and shown as it reported it; it never pauses or activates anyone.
- **Night count.** The "after-hours emergencies" tick is stored now and counted for the night message, but the rule that someone on the team must have emergency emails on and pass the test email comes in a later task; nothing sends night cards yet.

## Which licenses get which jobs (T153, D-983 to D-985, October 31)

- **License map.** Which ROC classes get which job types now comes only from the license map. A dual (CR-) class gets its residential class's jobs, KB-1 and KB-2 get the B jobs, and a row marked unclear (for example plumbing R-37R and gas line work) is never passed on.
- **Commercial-only.** A business whose licenses are all commercial-only (A, B-1, B-2, any C-) is stopped at sign-up; so is one whose licenses reach no home job at all.
- **Project limits.** R-62 quotes over $5,000 and R-61 quotes over $50,000 (top of the range) are refused when that is the business's only license for the job. The dual CR-61 has no limit in the map; please confirm whether it should carry R-61's $50,000 limit.

## Danger words, SAFE, and the emergency choice (T039, D-978 to D-981, October 31)

- **Every message is checked.** Each text, not just the first, is checked for the 911 list: gas or propane smell or hiss, a CO or other alarm going off, smoke or fire, a sparking or burning outlet or panel, a downed power line. A match gets the one 911 text and no business sees the request until she replies SAFE (or OK or Yes). The AI's reading never sends or stops that text.
- **Not on the list.** A burst pipe, an AC out at 92 degrees, no heat, feeling dizzy, a gas water heater that won't light, a fire pit, a detector that chirps: no safety text, a normal request. A street name like Smoketree Ave never counts, and her address answer is never checked.
- **A beeping alarm.** "Smoke detector beeping" gets one question: "Is it 1) a chirp every minute or so, or 2) an alarm that keeps going off?" Answer 2 gets the 911 text; anything else is a normal request.
- **Emergency or regular.** The choice text adds "Is this an emergency?" before the spec's words and "Reply 1 for emergency or 2 for regular." after them, so she knows how to answer (D-979). At night she first gets the count of businesses that take emergency requests at night; with none, she gets "Your request goes out at 8 a.m." and no choice.
- **For you to look at.** One test-design line says the "no business at night" text "holds the 911 line"; the spec's own wording for that text has no 911 line and the D-436 rule allows no other safety text, so the spec's wording was built (D-978).

## The trade question and two-trade messages (T042, D-998, D-999, October 31)

- **A second opinion.** Each request is read by the AI and also by plain keyword rules. When they disagree, she gets a numbered question offering every trade any of them named, up to three.
- **Her answer.** A number, "Not sure", or words of one option ("the AC one", "just a small repair") count; "repair" never reads as heating/AC. If her reply fits nothing, the same numbered question comes once more; after a second miss, Ask Hava goes with the keyword trade (if exactly one trade matched) or the AI's first reading, and moves on.
- **The job keeps its words.** Once she picks a trade, the job keeps the job type her own words named ("AC blowing warm air" stays "AC not cooling"), so AC-only businesses still get the card. That fixes the twin's six warnings.
- **Later messages.** More than 2 hours after her last message, a message about the same trade joins the open job only if at least half of its words (leaving out words like "the" and "my") are in the job's description.
- **For you to look at.** The "That's 2 jobs" and SPLIT texts and the keyword list living in the catalog file are not built yet; the rules that detect two trades and the ALSO / TAMBIÉN reply are, and the texts go to the task that owns the intake texts (D-999).

## Requests we turn away (T043, D-1009, D-1010, D-1011, October 31)

- **Not in our towns.** A request from a town outside the towns list gets "Ask Hava: We don't cover your town yet, so we can't take this request. Text us any time." and the request closes. The spec fixes no wording for this one, so please read it (D-1009).
- **A trade we do not offer.** She gets the spec's "We don't cover <trade> jobs yet" text and a line is noted so we can recruit.
- **Refused work.** A move that leaves Arizona, or a home watch or turnover cleaning request asking for rent collection, finding or screening tenants, showing the home to renters or leasing, gets the same text but is not counted as recruiting demand. Plain words like "renters check out" do not trigger it (D-1011).
- **For you to look at.** The owner email for new demand is not sent yet; the demand row is there for whichever task builds that email (D-1010).

## Who gets a card, pauses and the count line (T184, D-1018 to D-1021, October 31)

- **Jobs nobody else covers.** When no business that ticked the job type can get the card, it goes to every licensed business that left "also send me jobs nobody else covers" on. If even one ticked business gets it, the switch is not used.
- **Pauses.** A paused business gets no cards, and neither does one under your "all" switch, its trade's switch, or the switch of every town it would get the job through. Pausing the job's own town stops every business for that job, even one that also serves a neighbouring town.
- **Late cards.** A business that becomes able to take a job while it is still Open or No quotes yet gets the card then, with its own 24 hours from that moment. After that, nothing.
- **What she hears.** "Ask Hava: Got it. We'll send this to the 5 <trade> businesses on Ask Hava." (or "the 1 <trade> business"), the number being exactly who would get the card. If nobody in her town covers it, she gets the "We don't cover <trade> jobs yet" text and it is noted for recruiting.
- **SPLIT.** A request needing two kinds of business with nobody licensed for both gets "Ask Hava: This needs 2 kinds of business. Reply SPLIT to send it as 2 requests, one per trade." SPLIT (or DIVIDIR) opens the second job; each goes out alone.
- **For you to look at.** The Spanish versions of these texts are drafts for your translator. Nothing yet calls the late-card step when a business unpauses or ticks a new job type, and nothing yet reads your pause switches into matching: both are wiring for a later task (D-1021).

## What a business sees on a job card (T045, D-1024 to D-1027, October 31)

- **What's on it.** The town, the kind of place (house, marina, storage lot or ramp), the homeowner's approved description, her multiple-choice answers, "How soon: <her answer>" ("Needed by Wed" when she gave a day), "911 text sent: gas" (or CO alarm and so on) when that text went out, and checked card photos. There is no place on the card for a name, phone, email, street address or on-site contact.
- **The last check.** Every line goes through a final plain-code check. In any sentence with something that looks like a contact ("ask for Pat", "text me", "my number", an email, a street number, a phone number in any spacing or spelled out), that word and the rest of the sentence are removed. It leans toward removing too much, so now and then an ordinary sentence loses its end. If fewer than 5 words of her description are left, the card says "Plumbing job (details on the job page)".
- **For you to look at.** Both reviewers thought a contractor might read "911 text sent: gas" as "911 was called." That wording is fixed by the spec (D-436), so it wasn't changed. If you'd like it clearer, something like "We sent the homeowner our 911 safety text (gas)" would be a spec change.

## Task size numbers re-measured (D-1036, October 31)

- **What you approved.** Each task tells its worker roughly how much of its reading space it will use. Those numbers were stale (about half the real size), and nearly every task was over the old 20% limit. They are now measured fresh for every task, and the limits are 45% for ordinary tasks and 50% for tooling tasks.
- **Two calls Claude made.** A clean-up task that sweeps the whole app folder is no longer counted as reading every file in it, since it only searches it. The one clean-up task that also runs the full twin check (T126) measures 59%, so clean-up tasks got their own limit of 65%. Three finished twin tasks (T005 to T007) measure 63 to 69%; their numbers are kept as measured under a limit only they can use.
- **Keeping the numbers honest.** Every plan change now re-checks the numbers strictly before it is committed. Ordinary task merges still only note small drift, because every merge moves some numbers by a point and a task cannot fix the task list itself.

## Task size numbers no longer churn every plan change (D-1075, October 31)

- **What changed.** Each task's size number moved by a point whenever the shared architecture notes grew (almost every task reads them), so even a one-line plan fix had to rewrite about 90 task prompts. A stored number now stays as long as it is within 3 points of the real measurement and under the task's limit. The limit itself still binds the real measurement: a plan change fails if any task's reading actually goes over it.
- **Calls Claude made.** 3 points (about 24 KB of reading) was picked so roughly a dozen task merges pass between refreshes. The decisions log was suspected but turned out not to be the cause: prompts only paste the decisions they name. Separately, the PII scanner now prints a warning once the decisions log passes 75% of its size limit; it warns at 75% rather than fails, so a growing log never turns the build red by surprise; past 90% the plan-change check itself refuses to pass until the limit is raised or the file split, so the session that can act must. One task (T156, the intake question bank) sits exactly at its size limit, so the next plan change after it lands will have to give it the same "keep the budget it was built with" allowance three stage-1 tasks already have.

## T156 was reverted (FIX-MAIN, D-1053, October 31)

- **What happened.** The intake question bank (T156) was reverted because main went red after its merge. Its decisions D-1037 to D-1041 stay in the log but are void until T156 is re-run.

## A stuck fix for a broken main no longer stops the build for good (D-1099, October 31)

- **What happened.** Today `main` broke for the first time and the fix task (FIX-MAIN) failed its first try. Had it failed all three, or been blocked for any other reason, it would have stopped for good, and so would the whole build, until someone edited the runner's state by hand, which the rules forbid.
- **What the runner now does itself.** It waits at least 30 minutes, until its next cycle after that, then gives FIX-MAIN a fresh set of three tries on the same undo, with every earlier failure in its instructions. It retries at most three times, and each retry opens an issue saying what failed. Nothing is needed from you for those.
- **When a person must act.** If FIX-MAIN is still blocked after its third retry, you get one issue saying it is stuck, with what failed, the files and the commit it is undoing. Once the cause is fixed, `python3 -m runner --requeue FIX-MAIN --reason "..."` starts it again. If the undo itself went in and `main` is still broken, you get one issue about that straight away, because undoing it again cannot help; the build resumes on its own once `main` passes again.
- **What did not change.** `main` is still fixed only by undoing the bad merge, and it is still marked fixed only after the runner's own check passes on it.

## The test that kept turning main red for no reason is fixed (D-1086, October 31)

- **What changed.** A test of the phone-call client failed now and then (about six false alarms, and main went red after T156). The cause was in the test setup, not the app: the test picked a free network port, then started the fake vendor server on it, and another test running at the same moment could grab that port in between. The test now waits for the fake server itself to say it is listening on its port, and starts it on a new port if it could not get the first one.
- **Calls Claude made.** No test was loosened, skipped or retried, and the app's code did not change. The fake vendor server (a protected file) was left alone. One other crate (the AI tests) has the same setup and is left for a later fix.

## How a business's quote comes in (T046, D-1048 to D-1052, October 31)

- **The 24 hours.** Each business may quote for 24 hours from when its own card was actually sent, every day of the week. A quote with a phone number, email, link or "call me" line goes back to the business with a plain line saying what to take out; nothing it wrote is kept.
- **Edits.** A business can change its quote until the homeowner picks someone. After a pick (or after a pick that fell through) its quote can't be changed, though a business that hasn't quoted yet still can, up to the moment the picked business confirms. A business that withdrew and then sends a new quote inside its 24 hours is simply back in.
- **A pick that falls through.** That quote is marked "no longer available" and can't be chosen again; if it was the only one and every business's 24 hours are over, the request closes and the homeowner is told.
- **For you to look at.** The plan lists a table of sent-back quotes; it was not built, because a sent-back quote holds exactly the contact detail we refuse, and a table of just "a quote was sent back at this time" adds nothing yet. If you want a count of how often businesses try to slip contact details in, that is a small later change. This task also came out about four times its planned size (about 1,580 lines against 400), mostly tests and the required code notes; it was kept as one piece because the parts share one database step.

## What a quote card shows (T186, D-1111 to D-1113, October 31)

- **The same card for everyone.** A business previewing its own quote sees exactly the card the homeowner sees; there is one way to draw a card, with no "who is looking" switch.
- **In this order.** The business's name, its license line with the "check it yourself" link, "Ask Hava doesn't rank businesses; check it yourself.", "Independent business, not affiliated with Ask Hava.", "Gets emergency requests at night" if it ticked after-hours emergencies, then the six quote facts (trip fee, parts, permit, whether the price may change, earliest visit, Spanish), a plain line on what the quote type means, and the business's own words. Spanish pages get the same card in Spanish.
- **Worth a look.** The spec gave only two of the quote-type lines (firm price and free estimate). Claude wrote the other four (price range, recurring price, packages, visit fee) in English and Spanish after two read-through reviews. The Spanish uses "cotización" rather than "presupuesto", since most local Spanish speakers would say it that way. A "tonight" visit reads "the night of November 3", so the card stays right the next day.
- **AI summaries stay off.** No summary is stored with any quote. The switch can only turn on with your recorded decision and a privacy policy carrying the summary sentence. Even then, a summary using any word or number the business didn't write is thrown out. That is strict: a summary that only rephrases is rejected too, which is the safe side.
- **Still to come.** The Google and Yelp links (T165), the price line (T164) and the stored quote facts (T148) arrive with their own tasks; this card already has their places.

## Why a free lane sat idle this afternoon (D-1126, October 31)

- **What happened.** T156 (the intake question bank) looked ready in the runner's state, but every lane refused to start it: a plan change earlier today had made T156 wait for T187 in the plan file, and the runner never copied that new wait into its state file. The two halves of the runner disagreed, so lane 1 reported "idle" with a task that looked ready. Fixed: the runner now copies changed waits into its state.
- **The wait itself was longer than needed.** T156 only has to come after T050 (they edit the same intake file); waiting for T187 would have put it behind eight tasks instead of four. It now waits for T050, and T208 keeps its own order after T054 directly. Nothing else moves.

## Spending the week's budget by Thursday morning (D-1128, October 31)

- **What you asked for.** Use the week's tokens up by a few hours before Thursday's reset, as accurately as possible, instead of running dry on Monday and sitting idle for two days.
- **What changed.** The runner now follows a straight spend line from today's reading to the budget at 8:38 am Phoenix on Thursday (three hours before the reset). When the next task would put spending above the line, it waits until the line catches up, then claims; nothing else about pacing changed. It also runs one lane instead of two: the remaining stage-2 tasks are a chain anyway, one lane paces exactly, and it removes the claim races and update-merge conflicts that cost attempts this week. Two lanes come back by removing `spread` and setting `lanes` to 2.
- **The caveat.** The budget the line aims at (200M weighted tokens) is still the calibration from your "about 50%" reading, because the runner's own usage probe is still falling back to its ledger. Fixing the probe is next, so the line can aim at the real number.

## Every remaining task now runs on Opus (D-1143, October 31)

- **Your call.** With the budget to be spent by Thursday rather than saved, the 39 queued tasks that were set to run on the cheaper Sonnet model now run on Opus, and the 14 whose reviewer was Sonnet get an Opus reviewer. Finished tasks keep the model they ran on; T047, already running, finishes on its original setup.
- **Why not a second review instead.** The attempts lost so far came from plan gaps, merge conflicts and a flaky test, not from a reviewer missing something; a second reviewer would cost about as much as the worker. The stronger model on first attempts is where the tokens buy accuracy.

## The runner now reads your real plan usage (D-1155, November 1)

- **What was wrong.** The runner paced itself on its own estimate because the probe that should read the plan's usage never had a login to use inside the build job.
- **What changed.** The build action already reports the plan's live usage during each session; the job now keeps the last reading at the end of every session, and the pacer uses it for the next claim, so the Thursday spend line measures against the same percentage you see. No secret is passed around: the reading is taken from the session's own output after it ends.

## The spend line now runs on your real plan percentage (D-1167, November 1)

- **What happened.** The runner's first in-band reading came in at 6:02 pm: 59% of the week used, reset Thursday 10:00 am Phoenix. The line had been set in the runner's own estimate, which sits about 10% lower, so left alone it would have waited most of Sunday before claiming.
- **What changed.** The line now starts from that 59% reading and ends at about 97% at 7:00 am Thursday, three hours before the reset — about one task every hour and a half, each on Opus. The old 10% safety margin is gone; the three-hour time margin does that job now.

## T208 fits its context budget again (D-1227, November 1)

- **What was wrong.** T208, the step where the homeowner approves her job card before it goes out, had grown to 47% of a session's working memory, over the 45% limit, because the intake files it changes got bigger in T048 and T049.
- **What changed.** It no longer loads the fake sample-request list used for the routing test (that list belongs to T154 and T156, not to the approval step). Nothing it must build or test changed, and the limit stayed at 45%. It now measures 39%.

## A retry now learns what failed (D-1263, November 1)

- **What was wrong.** When a task's checks failed, the next attempt was meant to get the last lines of the failing step's output. It never did: on every failure since October 30, including T055 today, it got only the names of the failed checks and steps, so it had to guess what broke. Downloading the step's output was being refused, and the runner threw the refusal away without a word.
- **What changed.** The runner now writes down why the download was refused, so the cause shows the next time, and falls back to the error notes GitHub attaches to the failed check (file, line and message), which need no download. No permission or setting changed.

## No more pacing holds (D-1189, November 1)

- **What you asked for.** At 5:07 am Sunday: no more pausing; running out of the week's plan early is fine; don't go faster where slower gives a better result.
- **What changed.** The spend line is gone, so the runner claims the next task as soon as it fits the five-hour and weekly limits, and stops only when the week is about 97% used, until Thursday's reset. Everything that makes the work careful stays: one lane, Opus on every task, one independent review, the smoke test every cycle.
- **One thing to know.** GitHub's hourly timer for the runner is unreliable (it skipped seven hours overnight), so Claude starts the runner itself whenever the lane sits idle with work ready. A small change to let the runner schedule its own next run can come later.

## War games before anything goes live (D-1154, November 1)

- **What you asked for.** Once the build is done, and before going live or hooking Twilio up for real, Claude tries to break the business: every kind of homeowner and business, pranksters and people trying to burn AI credits, jobs finished with test-mode money you can see in the owner portal, run as chaotically as possible until a full run finds nothing new.
- **Where it sits.** Six new tasks run after the restore drill and before the final Opus audit, so the audit checks the fixes too. First a toolkit of fake characters (on both sides) and ways to cause trouble (duplicate messages, texts out of order, the clock at the 8 p.m. edge, a vendor going down, the AI answering nonsense). Then a money run: at least 60 paid jobs through Stripe test mode, with refunds and a dispute, where the ledger, Stripe and your owner portal have to agree to the cent. Then three rounds of at least 5 pretend business days and 100 jobs each, fixing what they find as they go, ending with a clean round and a report in `docs/phase2/war-games.md`. Everything uses fake people and fake numbers; no real person gets a text.
- **Worth a look: one new rule.** The plan already limited how many requests one phone can make and capped total AI calls per day, but one prankster could still burn the whole day's AI allowance. New rule AI-028 gives each step of a conversation its own small allowance, sized so an honest homeowner never runs out: no AI until she has had the consent text and given a ZIP in the area; 2 reads per message, 1 rewording per question, a few calls for the card and each change she asks for, 4 for a concept picture, 2 per photo for up to 3 photos. On top of that, a conversation gets at most 40 calls a day and a job 60. The call that writes her card is always kept back, so she always gets her card. Businesses' quotes have their own allowance, so a prankster can't stop real quotes being read. Long messages are cut to 1,600 characters before the AI sees them, but the plain card keeps everything she wrote. Past an allowance Ask Hava carries on with its plain rules and says nothing. The numbers are settings, tuned from the war games. A first draft with one flat cap was too tight for honest customers; a review caught it and this is the redesign.
- **Spend during the war games.** The AI is switched on on the test site for the rounds, using the test project's key on fake data, capped at $40 for the whole campaign. Texts use Twilio's test numbers only, so no real phone gets anything.
- **Worth a look: what happens with a finding that needs a plan change.** A fix that would change a rule or a test in the plan isn't made by the war games themselves; it comes to the top of this file for you. If the last round still finds something new, the report says so plainly and another round needs one more plan change.
- **Your API credit.** As you asked: when you set up the Claude Console at the account checkpoint, set it up under the same Anthropic account as your Claude subscription, so the live Claude key you make at Gate C draws on the $200 a month of API credit it includes instead of a separate bill. The account-checkpoint message and the Gate C checklist both say so now, and the checklist has you confirm it on the Console's billing page.

## The two missing pieces now have their own tasks (T240, T241, D-1215, November 1)

- **What changed.** The two gaps T048 found (below) each got a task of its own, placed in stage 2 right after the text pick (T054). T240 sends the texts a request gets when it moves on by itself: "no quotes yet" at 6 p.m., the two "closed" texts and "all quotes are in" with her quote-page link. It holds them to 8 a.m. to 8 p.m. in both Arizona time and the time zone of her phone's area code, without intake ever seeing her number. T241 hooks up Twilio's incoming texts for the first time, so a reply reaches the app at all, and inside an open request sends LIST to the quote list and restarts the 72-hour clock when she replies.
- **Bigger than it looked.** Checking the plan showed that no task took incoming texts from Twilio into the app at all, not just the LIST and clock pieces. T241 covers that too. Journey J1, the stage 2 cleanup, the day-3 check-ins and the HELP follow-ups now wait for these tasks.
- **Still open, for later.** The 24-hour reminder and the 72-hour close still check quiet hours in Arizona time only. Texts from business phones reach the app but nothing answers them yet; the business-reply tasks will need a plan change to add that. The "That's 2 jobs" texts (D-999) are still open too.

## Two pieces still need a task: some request texts and the inbound wiring (T048, D-1198, D-1199, November 1)

- **What is missing.** When a request moves on by itself (the 6 p.m. move to Open, a close with no quotes, a close after quotes with no pick, "every quote window has ended"), the system records that a text to the homeowner is due, but nothing sends it yet. The plan gave this to T048; it turned out bigger than T048's size limit, because the text needs the quote-page link and the homeowner's own time zone. The runner should give it its own task.
- **Also not wired yet.** The code that answers LIST and that restarts the 72-hour clock when she replies is built and tested, but no incoming text reaches it until the task that routes replies inside an open request exists (the same gap as D-999).
- **Call-backs.** When a homeowner can't be reached by text or email, Ask Hava now raises one call-back alert for you: urgent ones (Today, emergency, or a 911-type word) are due within 24 hours and go in your 9 a.m. / 3 p.m. push; others are due within 4 days. The parts that notice "can't be reached" (failed texts, web chat) come with later tasks.

## Closing a request by text (T049, D-1200 to D-1203, November 1)

- **What closes.** "CLOSE 1042" (or CERRAR 1042), "CLOSE ALL", the close button on the quote page, or a clear message like "please cancel my request", "never mind", "no longer need it", "ya no lo necesito". The word "cancel" alone never closes anything: it is an opt-out, which stops texts but leaves the request alone.
- **Worth a look.** Spanish "ya no" closes only when it is the whole message (or "ya no lo necesito" and the like), because "el aire ya no funciona" means the AC stopped working. The phrase list is short on purpose; tell me if you want words added. A phrase counts only as its own sentence, so "the last plumber had to cancel the job, can you find someone?" and "I don't need it today, next week is fine" keep the request open (D-1203).
- **Several open jobs.** She gets "Close which?" with each number and CLOSE ALL, and nothing closes until she answers. A message that only mentions cancelling ("I had to cancel the plumber") gets "To close request 1042, reply CLOSE 1042."
- **Not wired yet.** Like LIST, this waits for the task that routes replies inside an open request (D-999), and for the quote page's close button route.

## The homeowner's quote page (T052, D-1233 to D-1237, November 1)

- **What she sees.** At her private link: "Your quotes for request 1042", "Free for you. The business you pick pays Ask Hava a set introduction fee.", the no-ranking line, "Every eligible quote shown, in the order received. #1 means first received, not first choice.", then each quote headed "Quote #1", "Quote #2", "Quote #3" in the order they came in, each with "Ask Hava doesn't rank businesses; check it yourself.", the business's own words, a Pick button and "or reply 1 YES" beside it. A quote that can no longer be chosen keeps its number and says "No longer available". The LIST line and "Ask Hava is not a contractor..." are at the bottom.
- **The link.** Nobody can guess it; search engines are told not to list it; it stops working 30 days after the request closes. A new link makes the old one stop at once.
- **New quotes.** With JavaScript the page checks every 30 seconds and adds new ones, and a screen reader hears one short line ("2 new quotes added below.", with "1 quote is no longer available." added to the same line when one drops out). Without JavaScript a reload does the same.
- **Not there yet.** The business name, license lines, price and the other quote facts on each card (nothing stores them yet), the Close button, the Pick step itself (T055), Spanish, and the "still open" line after a STOP (it shows after a CANCEL). Each is logged in D-1236 for the runner.
- **Needs an owner: numbers on the page and in the LIST text can differ.** The page keeps a quote's number when it becomes unavailable; the LIST text (T047's `list_rows`) skips unavailable quotes, so after a failed pick "3 YES" by text can mean a different quote than #3 on the page. A quote confirmed late can also slot in ahead of later ones. Fixing it needs either a stored arrival number on each quote (a `quotes` migration) or `list_rows` keeping unavailable quotes in its numbering; neither file is T052's, so a `quotes` task must take it (D-1233, D-1237).

## The accessibility checks (T053, D-1238 to D-1241, November 1)

- **What runs.** Every page the app serves (today only the quote page, in five states: no quotes, three quotes with one gone, paused after CANCEL, after a pick, closed) is checked at phone, tablet and desktop widths: axe-core's WCAG 2.2 AA rules, one main heading, landmarks, a skip link, the page language, tap targets of 24 px, contrast, no sideways scrolling at 320 px or 400% zoom, larger text spacing, reduced motion, and the status and alert roles.
- **New pages can't be skipped.** The page list is read from the app's routes; a new page with no test data fails the run.
- **Worth a look.** It isn't the required Ally check yet: the Ally workflow is still a placeholder until T173 switches it on. No page has a "Get help" link yet, so "help in the same place" passes for now; the first page that adds one fails until every page has it.

## The pick code and "2 YES" text picks (T054, D-1243 to D-1247, November 1)

- **The code.** Picking on the page needs a 6-digit code by text: good for 10 minutes, 5 tries, then a 15-minute wait. A call reading the code goes only when she taps for it, and never between 9 p.m. and 8 a.m. unless she asked from that phone. Each number gets at most 5 codes (3 calls) a day, each job 10, and if Ask Hava's daily total passes your threshold, codes stop and you get one urgent alert that day.
- **"2 YES".** Works when she has one request waiting for a pick. The first time, she gets the "By picking, you agree to the Terms" line and "Reply 2 YES again to pick"; the repeat picks. With two requests waiting, Ask Hava asks her to reply like "1042 2 YES". A second YES for another quote replaces the first pick and the first business is told. With nothing waiting she gets where each request stands.
- **CANCEL.** A pick waiting for the business's Confirm is withdrawn and that business told; no new pick until she picks or closes on her page.
- **Worth a look.** The reply says "You picked quote 2 for request 1042" rather than the business's name, because business names aren't stored yet (D-1243). "Per day" means the Arizona calendar day (D-1244). Nothing calls these yet: the text dispatcher and the page's Pick button come in later tasks (D-1247).

## The pick review step (T055, D-1248 to D-1252, November 1)

- **What she sees.** Tapping Pick on a quote opens a check step: what happens next, "or reply 2 YES", a "Go back" link, and the final Pick button with only "By picking, you agree to the Terms" beside it (the link underlined, in the link colour). No $100 cap and no end time on this step.
- **Not finished yet.** The step tells her a 6-digit code comes next. The final Pick doesn't pick anything yet: it says "Nothing was picked" until the code step (T187) is built (D-1248, D-1251). She can pick again while the first business hasn't confirmed, as the "You can still pick another quote" line promises, but the quote page still hides its Pick buttons then; that needs a follow-up (D-1251). The "Done" page after a pick is ready for that task: the heading gets focus, "Add Ask Hava to your contacts" and "Know someone who needs quotes? Send them askhava.com." The emergency switch and a Spanish page are open (D-1249).
- **Worth a look.** A real browser's form posts are refused by the site's cross-site check (D-1250): the "no-referrer" setting makes the browser send `Origin: null`. Every form on the site is affected; a fix is proposed for a security task.

## The pick code and contact form (T187, D-1264 to D-1266, November 1)

- **What she sees.** After the check step comes one form: how the business reaches her (a phone call through an Ask Hava number, so they never see her number, or an email she types), then the 6-digit code box. She can type, paste or let her phone fill the code. It says a code works for 10 minutes and that "Send a new code" keeps her answers.
- **Mistakes.** If something is missing, the page title starts "Error:", a box at the top lists each problem as a link to its field, and everything she typed stays.
- **Not finished yet.** No code is sent and nothing is picked: the form says so at the top. Sending and checking the code, and saving the pick, need wiring that no task owns yet (D-1264). Messages for a wrong or run-out code come with that wiring.
- **Worth a look.** There is no pop-up warning a minute before the code runs out; the 10-minute limit is stated up front instead, and a new code is one press away. The rule asks for a warning shortly before the end; that comes with the wiring (D-1265).

## How intake asks its questions and how sure it is (T156 again, D-1269 to D-1273, November 1)

- **What was built.** This is the second try; the first was taken back on October 31 (D-1053). The trade's questions are asked one at a time in the question bank's order, "Not sure" last on every list, never more than 8. A smell answer that doesn't say what kind asks the exact smell question once; "Gas" or "Burning" sends the 911 text. Intake goes on without asking the trade question only when its readings agree and are sure enough; otherwise it asks. None of it is wired into the live conversation yet.
- **The test set is far from the target.** The app checks itself against its 370 sample requests each time the catalog changes. On the current keyword rules it gets 21 of 370 right (5%), against the 90% target. The keyword rules cover few trades and little Spanish, and the build has no real AI to test with yet. The number is shown as it is, not adjusted.
- **The knowledge base's test file isn't used yet.** `test_set.csv` names its trades and job types in the knowledge base's own words (for example "fridge", "range_oven"), which don't match the catalog's job types. Someone has to map them before those messages can be run.
- **Two pieces still have no owner.** When intake can't tell which kind of job it is, the job is marked "Job type not certain" and goes only to businesses licensed for every possibility. But the job card has no line to show that mark, and there is no text yet telling the homeowner "We couldn't tell which kind of <trade> job this is". Both are left for the tasks that own the card and the homeowner wording.

## Showing the homeowner her card before it goes (T208, D-1274 to D-1277, November 1)

- **What was built.** Before a job card goes to businesses, the homeowner gets it by text: the whole card when it fits in 2 text segments, otherwise a link to it. She can reply SEND (or OK, YES, ENVIAR) to send it now, or EDIT (CAMBIAR) to change it. If she says nothing, it goes after 30 minutes. Emergency jobs skip this. The app keeps a fingerprint of the card she saw, and only that exact card may go to businesses.
- **The EDIT reply is new wording.** "Ask Hava: Sure, what should we change on request 1042? Tell us in one text and we'll show you how it looks now. Nothing goes out until you've seen it." After EDIT, nothing goes until she has seen the changed card.
- **Spanish cards will nearly always go by link.** Spanish accents make the text longer to send, so the full card rarely fits in 2 segments. The Spanish wording is still a draft for the native-speaker review.
- **The 30 minutes start when she gets the text (D-1278, D-1279).** If the text is held overnight by quiet hours, the clock waits too. If the text can't be delivered, the card doesn't go out on its own; who gets told then isn't built yet. If she asks to change the card and it comes back the same, she still gets it again with a fresh 30 minutes.
- **Not connected yet.** Nothing calls this step until the conversation wiring is built, and the sender that texts cards to businesses doesn't exist yet. The page behind the link is T095's.

## Page and journey checks on every change (T173, D-1280 to D-1283, November 1)

- **What was built.** Every change now runs the browser journeys as part of `Ci` and the accessibility suite (axe at phone, tablet and desktop widths) as `Ally`. One failing check in either turns it red, so the change can't merge. Any axe result that needs a person to look at it is listed on the run's summary page.
- **The image now carries the small browser scripts.** The production image compiles the quote page's script and keeps only the result. Nothing serves those files to the browser yet, so the quote page still works the way it does without JavaScript (D-1235).
- **The homeowner journey check is only half there.** The stage-2 proof is meant to walk a homeowner from her first text to picking a quote. Today only the quote page and the pick form can be walked, and the check jumps straight to the code-and-contact form because the real final Pick button doesn't send a code yet. Missing: the first four steps (text in and consent, ZIP and trade, urgency and questions, the card), which need T241 so the app can receive a text, and the checked pick code, which needs the Verify wiring. Those steps aren't in the check at all; this note and D-1280 are the only record of them. Stage 2 shouldn't be called finished on this file alone.

## Deliberate-break checks for licenses, texting consent and quiet hours (T056, D-1285 to D-1289, November 1)

- **What was built.** A list of 50 small deliberate breaks to the license, opt-out, consent and quiet-hours rules (for example "quiet hours end at 9 p.m. instead of 8" or "STOP is no longer an opt-out word"). A script puts each break into the code for a moment, runs the tests that guard it, and puts the code back. If the tests still pass with the rule broken, the check fails. Every change that touches one of those files runs the matching breaks; every night runs all of them. All 50 were caught when this was built.
- **Stripe's address list.** Every night the build downloads Stripe's published list of the addresses its payment notices come from and compares it with the copy the app uses. Any difference fails the night, so the copy gets updated in a normal change. Today they match.
- **Worth a look.** The wider automatic tool (cargo-mutants, which invents thousands of breaks by itself) runs every night but only reports for now. The plan says each break it finds that the tests miss is either covered by a new test or written down as harmless after a review, and no task yet owns that list (D-1286). Two kinds of break the plan names were left out because the code they would break doesn't exist: there is no list of "yes" words, because writing in at all is the consent (D-1287).
- **A gap in the plan, fixed for now.** The list of breaks quotes exact lines of code. Later tasks that are allowed to change those code files aren't allowed to change the list, so an ordinary edit could have blocked their own change for a reason they can't fix. Now a change like that is reported as "stale" and passes; the nightly run still fails until the list is brought up to date, which makes the build stop and fix it the next day. No task is yet assigned to keep the list current, so that next-day stop is the only thing that catches it (D-1285).

## The build checks its own work before handing it in (harness change, D-1300, November 1)

- **Why.** Of the 85 tasks done, 18 needed a second try, and each second try costs about a million tokens. In 10 of them the first try failed a GitHub check the worker never ran on its own branch: the rule that a task changes only its own files and the decision log stays in order (T047, T167, T184), the scan for personal data (T176), the npm security audit (T227), a Python test (T055) and the test-coverage floor (T020, T022, T033, T036).
- **What changed.** A new script, `scripts/prehandin.sh`, runs those same checks on the task's branch against the latest `main` in about 20 seconds. Every task prompt now tells the worker to run it last, after the smoke test. And the runner runs `main`'s copy of it itself when the work is handed in: if it fails, nothing is pushed, the session is handed the failure and gets up to two tries to fix it in the same session, the cheap way. Only after that does the attempt count as failed, and then the next try reads exactly what failed.
- **What it doesn't cover: test coverage.** Measuring coverage needs a second, special build of the whole app: about 4.5 minutes from cold and still about 4.5 minutes warm here (the 4 tasks that failed it would each have needed it), plus 5 GB of disk. That's past the 10-minute limit a single step in the runner's session gets, once the smoke test is counted. So coverage stays in GitHub's check only. The follow-up worth considering: put a fast coverage estimate in the prompt for tasks that own money, privacy or licensing code, or give the runner's job a separate coverage step with its own cache.
- **Worth a look.** The gate can only fail work on a real check result. If it can't run (an older `main`, a timeout, a git problem), it lets the work through and GitHub's checks still decide, as before.
- **A side finding.** The prompt-size check measures three already-finished tasks (T038, T156, T208) over their 45% limit now that the architecture file has grown. They're done, so it changes nothing for them, but the strict check fails until a plan change exempts finished tasks the way it already exempts T005 to T007. Their stored numbers are left as they were. After merging `main` in (T056 grew the architecture file again), one *unstarted* task also measures over: **T170** (the harness task for conditional gate answers) at 51% against its 50% limit, so its stored 50 is kept for the same reason. Before T170 is claimed it needs a trim (drop one read, as D-1227 did for T208) or a plan note raising its limit; the overseer will fold that into the next plan change.
- **After the independent review (same change).** The gate now skips a check the branch doesn't have yet instead of blaming the branch, and tells the worker to bring `main` in with a plain merge. A git problem (no common history with `main`) never counts as a failure. Anything the gate prints is scrubbed for keys, phone numbers and emails before it's saved. Workers run the full gate (the npm and cargo audits too, which need the internet): the runner's GitHub job has internet access and already installs npm packages for the smoke test, and the runner's own check at hand-in stays the quick, offline part.

## The business job page and short update texts (T213, D-1290 to D-1294, November 2)

- **What was built.** The data behind each job's page for businesses: the card the homeowner approved, every answer she gave, anything she adds later, how many businesses got the card and how many have quoted. Only a business that got the card can open it, and anything she typed passes the same filter as the card, so a phone number or email she wrote never shows.
- **Short texts.** A check now holds the texts that tell her about her quotes to short sentences (15 words, or 20 where the spec sets the exact words), each with the link to her page and no prices, except the LIST reply. Her other texts after the request goes out ("request is out", "no quotes yet", "closed", the text-pick replies) are held to 20 words a sentence. Every text to a homeowner is either checked or on a named list of ones left out, so a new text can't skip the check. Today's texts all pass.
- **Two different quote counts.** The business job page counts the quotes she can still see (a withdrawn one drops off); the "3 of 7 businesses quoted" text still counts a business that quoted and then withdrew.
- **Worth a look.** When she adds details later, the businesses should get an email about it. No task builds that email yet; it is flagged for the plan.

## The texts a request sends by itself now go out (T240, D-1301 to D-1303, November 2)

- **What was built.** The four texts that were recorded but never sent now go to the homeowner: "No quotes yet" at 6 p.m., the close after 5 days with no quotes, the close after 3 days with no pick, and "All quotes are in ... 2 of 3 businesses quoted" with her quote-page link. This closes the gap listed under T048 above.
- **Quiet hours.** Each one waits for 8 a.m. to 8 p.m. in both Arizona time and her phone's own time zone. A text held overnight is dropped if the request moved on meanwhile (she picked, or it closed), except the close text itself, which still goes in the morning.
- **Who never gets one.** Someone with no consent record, and anyone who texted STOP (her request carries on by email and the quote page).
- **Worth a look.** Sending "All quotes are in" makes a fresh quote-page link, and the earlier link (in the first-quote text) stops working at once, as the quote page already does for any new link. Tell me if older links should keep working.
- **For the account checkpoint.** The worker sends these only when the two vault keys are set; in the test and live projects it refuses to start without them.

## Workers keep their memory warm and read less at the start (harness change, D-1317, November 2)

- **Why.** Claude keeps the conversation so far in a short-term cache, so each new step re-reads it cheaply. For the worker that does a task, that cache lasted only 5 minutes. The worker waits about 6 minutes for the smoke test, so the cache ran out, and the next step paid full price for the whole conversation again. On T173 that was 144,000 tokens, half of everything it wrote to the cache. The start of each task also loaded big files the prompt already contains, plus whole files of 300+ lines that every later step then carried along.
- **What changed.** The worker's cache now lasts an hour: a documented Claude Code setting, which I tested here to confirm it works for workers. The prompt tells the worker to check on the smoke test at most every 4 minutes, never to sit silent longer. The start routine no longer re-reads the brief, the build state or the progress log, because the prompt already pastes the rules and the runner already checked the task. A new rule says to read only the needed lines of any file over 200 lines. Any command output over 15,000 characters now arrives as a short preview and a file to open, instead of sitting in every later step.
- **Expected saving.** About 15–20% of a task's usage from the cache alone, and roughly as much again from the smaller start: around 50M weighted tokens over the 148 tasks still queued. The prompts got slightly shorter, not longer.
- **Worth a look.** An hour-long cache costs about 60% more per token written (API price list). With the new 4-minute check-ins the long silences should mostly go away, and then the hour-long cache only pays off if more than about 6 tasks in 10 still have a silence over 5 minutes. It stays for now; the first 5 tasks after this merges decide. If their logs show no more silences, the setting comes out.
- **Retries keep their failure note.** The worker used to read the build state, which is where a retry's "what failed last time" note lives. Now the runner's session hands that note to the worker directly, before the task prompt.
- **Task sizes on file.** 68 tasks' stored size numbers changed, most by 4 points. They were out of date on `main` (the architecture file grew with T213 and T240), and this just catches them up to what they measure. The strict size check drops from 72 problems on `main` to the 4 known ones (T170, T038, T156, T208). Correction to what I first reported: the stored numbers don't only ratchet up; they follow the measurement both ways within 3 points. The real gap is that the everyday check doesn't flag stored numbers that have gone stale, so they can reach `main` that way.

## A finished task was thrown away over a comma (harness change, D-1328, November 2)

- **What happened.** T241 (the route that lets a homeowner's text reply reach the right request) was built, reviewed and passed the new pre-hand-in gate, then the runner's own session typed the two worker IDs into one flag separated by a comma instead of two flags. The runner looked for a transcript file named with that comma, found nothing, and treated the finished work as "no model ran", which fails the attempt by rule. About 48 minutes and roughly 1.8M plan tokens were lost; the task went back in the queue and the next run retries it.
- **What changed.** The runner now reads IDs joined by commas or spaces the same as repeated flags, and the session's instructions say to use one flag per worker. The rule that a hand-in with no evidence fails stays as it was.
- **Worth a look.** The worker never pushed its branch, so nothing of that attempt survives; the retry starts fresh. If a second attempt of any task is ever lost to a formatting slip like this, the fix is to make the runner read the agent IDs from the session itself rather than from a typed command.

## The runner checks a task's plan before it starts one (harness change, D-1350, November 2)

- **What changed.** Before the runner hands a task to a worker, it now checks the task's plan: does the task fit in the worker's memory; does every file its tests or requirements name belong to it or to an earlier task (or already exist); did every earlier task it builds on leave its files on `main`. A task that fails is held as a "plan gap" with no attempt used, the build status page lists it with the reasons, and the runner moves on to the next task. Once the plan is fixed, the task is picked up by itself.
- **Why.** A worker that starts a task with a hole in its plan spends an attempt (about a million tokens) finding the hole. The check costs a fraction of a second.
- **Size numbers got smaller.** The size check used to count the whole architecture file (177,000 characters, about a fifth of a worker's memory) for almost every task, though workers only read its layout section and a few lines. It now counts what they read. 215 tasks' stored size dropped, by 6 to 19 points (17 typical); the four tasks that were over their limit are now within it, and the strict size check has no problems left. A section a prompt itself points to ("architecture section 8") is still counted in full, which raised six tasks (the stage cleanups among them). T170, finished in October, keeps its old 51% on record, as T005 to T007 do.
- **Already done, nothing to change.** The handover asked to trim T170 and T172 before they ran and to move T170 to Opus. Both finished on October 29 and 30, so neither applies; every task still waiting is on Opus except T136 (the Haiku docs task that runs the journeys on the test site; its third try goes to Opus by the existing rule).
- **Plan gaps found on the first run (left for you or the overseer to decide).** (1) T148, T151 and T104 paste an old decision (D-353, replaced by D-491) naming two test files no task writes. After the review, an old decision shown only as history never holds a task, so these three are no longer held. (2) T089 names the deploy notes (`docs/deploy.md`), which T135 writes much later; T089's requirement says to record a measured setting there. (3) T024 (finished) lists `app/catalog/src/tests/restricted_words.rs` and T045 (finished) lists `migrations/0068_quotes_card_text.sql`; neither file exists, as the work landed in other files. Because T057 (the stage 2 cleanup) depends on T024, the runner would hold T057 as a plan gap until the plan stops listing that file.
- **Worth a look.** Item (3) would have held the next cleanup task; the separate plan change D-1361 (below) took the two never-written files off T024's and T045's lists, so after it the check holds nothing but T089, once T089 is next.
- **After the independent review (same change).** If the check itself breaks, the runner carries on without it instead of stopping, and any hold already on record stays as it was. A hold keeps the time it began, even when its reasons change. A task that stops being next in line keeps its hold on the status page until its turn comes round again; that is on purpose, since the problem usually still stands.

## Two finished tasks listed files that were never written (plan change, D-1361, November 2)

- **What happened.** The new plan-health check found that two finished tasks, T024 (the AI connection) and T045 (the anonymous job card), each still listed one file they never wrote: a separate test file for the restricted-words list, and a database migration to store the card text. A third task that waits on T024 (T057, the stage 2 cleanup) would have been held because of it.
- **What they really built.** T024 put the restricted-words tests inside its own AI test file instead. T045 built the card and its contact-detail filter as plain code with no database table. The card text is fixed by T045's own filter (running it again never changes the text, so every business gets exactly the same card), and a later task (T208) stores a fingerprint of the card the homeowner approved, not her words, so only that card goes out.
- **What changed.** The two unused file names are taken off those tasks' lists. Three waiting tasks (T148, T151, T104) also stop carrying an old decision (D-353) that pointed at two test files a later plan rewrite (D-491) had already moved to other tasks under new names. Nothing is lost: every requirement and test still has an owner.
- **Worth a look.** Nothing for you to decide. A separate question about T089 and the deploy notes is not part of this change.

## A competitive review now sits between the build and the war games (plan change, D-1339, November 1)

- **What you asked.** A mandatory "Pre-war-games competitive gap analysis and feature readiness review" between the finished, verified build and the war games, without disturbing the build. Your full instructions are saved word for word in `docs/reviews/pre-war-games-review-brief.md`, and that file is the review's requirement.
- **Exactly where it sits.** It is a new task, **T242**. It runs right after **T139**, the restore drill. By then every build task, the stage-5 audit and cleanup, the test site's four journeys, the real-AI test and the security scan are done. It runs right before **T234**, the first war-games task, which now waits for it. The other war games (T235 to T239) follow T234 as before, so all of them wait too, along with the final audit, the handover pack, "Finished" and Gate B. Nothing was removed or reordered. No other task's goal changed; T139 and the war-games prompts (T234 to T239) only re-quote the edited brief line about the war games.
- **What the review must produce.** A document titled "ASK HAVA — PRE-WAR-GAMES COMPETITIVE & FEATURE READINESS REVIEW" with the comparison matrix, a P0/P1/P2 priority for each item, legally blocked items listed apart, and answers to your eight questions. A second file holds the recommended feature plan and a decision log. Runhome is researched from public sources only, and each claim is marked as verified, marketing or speculation. Your earlier Runhome notes (price range before quotes, inspection-report upload, time-to-quote and win-rate measures, cold start) are included.
- **What is authorised and what isn't.** The review is mandatory. Building anything it recommends is not: every feature waits for your approval. The fees ($25 / $75 / $199; ongoing work at 4 months, capped at $75) and the business model stay as they are unless the review gives you a strong reason. Nothing turns Ask Hava into a contractor or construction manager, and anything near Arizona's contractor-licensing line (the "Hava, help me handle the rest" idea above all) is marked for a lawyer's review. Nothing goes live, and there are no paid rankings. I have not started the review or built any feature.
- **Scope.** Your brief talks about a national launch. You answered: "We will run it small market first with the plan to expand." So the build stays Lake Havasu City only. The review treats expansion (finding businesses where no one has signed up, growing without a person handling every job) as planning questions. Any answer that would change the scope comes back to you as a separate plan change.
- **The pause before the war games.** When the review is done, it adds a section here asking which P0 items you want built before the war games, or none. Any you approve get added as new tasks, built, tested and verified before the war games start. **Worth a look:** the task system can't hold a step for your answer at this point, because its gate types are fixed in a protected file. For now the pause is held by whoever is watching the runner, not by a machine. If you want a machine to hold it, that's a small harness change.
- **Later, not now.** Once any approved features are built, a further plan change will extend the war games to also test missing business networks, failed outreach, emergency demand, abandoned quotes, cancellations, fee disputes and abuse attempts. I left the war-games instructions untouched today, as you asked.

## Texts sent to Ask Hava now reach the app (T241, D-1307 to D-1311, November 2)

- **What was built.** Twilio's two webhooks (a text arriving, and a sent text's delivery status) now have routes. Each one is checked against Twilio's signature first and refused otherwise. A text is handled once even if Twilio sends it three times. In order: STOP (or any opt-out word) ends there; HELP gets only the HELP reply, even from someone who opted out; anything else from an opted-out number gets nothing; a text from a business phone is recorded only; everything else goes into the homeowner's request.
- **Inside an open request.** LIST or LISTA gets the quotes list; any other reply restarts the 3-day no-reply clock and carries on as before (CLOSE, cancel, "2 YES", the 911 screen).
- **Worth a look.** The HELP reply says "2 days, or within 24 hours if your job is urgent" until there's a setting for it. LIST can't name businesses yet (there's no business name on file), so for now a LIST with quotes waiting gets no list; it still counts as her reply, so the 3-day clock restarts and nothing is lost (D-1310). Any step that fails on a text is now logged by its error name, never its content (D-1311).
- **For the account checkpoint.** The test and live projects need `ASKHAVA_PUBLIC_BASE_URL` (the app's public address, which Twilio signs) or the web process won't start; Twilio's messaging and status webhooks then point at `/webhooks/twilio/sms` and `/webhooks/twilio/status` under it.

## The rate-limit task no longer waits on the deploy notes (plan change, D-1377, November 2)

- **What happened.** The plan-health check found that T089 (rate limits) was told to write down which header carries a visitor's real address in the deploy notes (`docs/deploy.md`). Those notes are written by T135, which sets up the test site two stages later, and the header can only be measured once that site exists. The runner would have held T089 when its turn came.
- **What changed.** One sentence of the security rule (SEC-040) now says the setting is `ASKHAVA_CLIENT_IP_HEADER` and that its measured value goes into the deploy settings table as part of the test-site task, not the rate-limit task. T089 builds the limits and reads the setting; T135 measures it and records it, as its own instructions already said. No code, test or fee changes.
- **Housekeeping.** The same pass corrected a stored size figure for T241 (the inbound-text task, just finished) that no longer matched; it was the one problem the strict prompt check reported on `main`.
- **Worth a look.** Nothing for you to decide. When you set up the test project, the deploy notes will tell you which header value to enter.

## Failed texts now fall back to email or a call-back for you (T094, D-1378 to D-1382, November 2)

- **What happened.** A text that fails is tried again 10, 20 and 30 minutes later. If the third retry fails too, a quote link or missed-call text goes by email (and shows in the portal) when there's an email on file. A homeowner with no email becomes a call-back alert for you: due in 24 hours for an urgent job, 4 days otherwise.
- **Emails.** Every email now goes through one outbox, once each, with the footer the rules require: why they get it, a "Manage email notices" link and the Ask Hava LLC P.O. box. Above 90 of the free plan's 100 a day, only the open-cards, missed-cards and weekly digest emails wait for midnight UTC; job cards, picks, reminders and receipts still go. A provider "limit reached" refusal waits and is never dropped.
- **Worth a look.** When you rent the P.O. box or private mailbox, its address goes into a setting (no home address is accepted). The opt-out email uses the exact opt-out text, which says "at this number"; in an email that reads a little oddly. Changing it would be a spec change, so say if you want it reworded. How Resend counts its day (midnight UTC is assumed) gets checked before going live.

## The retry now sees why coverage failed (harness change, D-1398, November 2)

- **What happened.** T225's first try failed the coverage floor in Ci. The runner tried to read the failing job's log to tell the retry what broke, but GitHub's tool refused to print it because the log had colour codes in it. The second try got only the step name.
- **What changed.** The runner now asks for the log anyway and strips the colour codes itself, as it already did for other logs. Nothing else about failure handling changed.

## Flat-fee mode needs its own card wording (T060, D-1417, D-1418, November 2)

- **What happened.** The fee-mode switch (tiers or one flat fee per job type) is built: switching is logged, and every business must accept a new card authorization before its next charge. But the card authorization text you approved quotes the $25 / $75 / $199 tiers, and there is no wording yet for flat mode.
- **What I chose.** I did not write legal wording for you. The system stores the exact text each business was shown, with its version and time. Before the switch is offered in your owner portal, the flat-mode wording needs your go as a spec change.
- **Worth a look.** The version number for the card wording and the one for the fee mode currently share one counter; whoever next changes either must raise it past both. A later task splits them. Flat mode keeps the $75 cap on recurring services.

## A status page you can read any time (harness change, D-1462, November 2)

- **What changed.** The build's status page on GitHub (STATUS.md, linked from the README) now opens with a short dashboard: one line saying what the build is doing right now, how many of the tasks are done, which stage it is in, how much of the week's tokens is used and when they reset (in Phoenix time too), and how long ago the runner last ran, with a warning if that was more than 90 minutes ago.
- **New on the page.** A "Last 24 hours" table of every task that finished or failed that day, how long it took and, for a retry, the start of why the earlier try failed; the plan and harness changes merged that day; and a "Needs attention" list that also flags a build hold or a plan-check problem.
- **Worth a look.** The task count says "of 230", not "of 228": it counts every build task except your owner gates, the same way the progress figure always has. The page flags a plan check only for tasks still to come. Right now that is two queued tasks (T189 and T079), whose stored size estimates are out of date; tasks already done are only counted. This does not stop the build, and a small plan change will refresh the estimates.

## The build checks coverage before handing in (harness change, D-1440, November 2)

- **What happened.** Money, privacy and licensing code must stay at or above 95% tested. That was only checked after a task was handed in, so a task that dipped below lost a whole attempt (T225 this morning).
- **What changed.** When a task touches one of those parts, the worker now measures it before handing in, the same way the final check does, and fixes a dip in the same session. Tasks that do not touch those parts are not slowed. The worker is also told the time by which it must hand in (30 minutes before its time slot ends), so a session no longer runs out of time with its work unhanded.
- **Worth a look.** The measurement takes about 5 minutes, because it has to run the whole-system tests that exercise those parts; measuring a part on its own gave a wrong low reading (61% instead of 99%). If it runs past 6 minutes, the worker skips it and the final check still decides. On the build machines it always starts from scratch, so for now it will often run out of time except on payment changes; keeping its build between runs is a follow-up.
- **A gap in the plan.** The 95% floor for the catalog's fee-rules file points at a file that does not exist, and no task is set to build it, so that floor is never checked. It needs a plan change to give it an owner (or to move the floor to where the fee rules really live).

## The runner now proves stages 2 and 4 itself, and the war games wait for your "war games go" (harness change, D-1473, November 2)

- **Stage proofs.** Each stage ends with a list of things that must be true. Until now, only stage 1's list was checked by the runner itself; for stage 2, the session watching the build checked it by hand this morning. The runner now checks stages 2 and 4 itself, item by item: for each item it knows which test proves it and which nightly check must be green, and it waits until that test exists and has passed on a night that includes all the stage's work. Stages 3, 5 and 6 are still recorded by hand, because each has an item no nightly test proves: stage 3's mutation report (it only reports for now), stage 5's chaos run and audit, and stage 6's live sandboxes, test site, drills, your review and the war games.
- **Worth a look: the stage-2 record stays, but it was made by hand.** The stage-2 proof recorded this morning rests on a homeowner journey test that covers only part of the journey (the quote page and part of the pick; see "Page and journey checks on every change" above). The runner's new check would not have accepted it, because the first four steps and the full pick aren't in that test. It stays, because every stage-2 rule is checked off and every stage-2 task is merged.
- **A gap in the plan.** No task is in charge of adding those missing steps to that test, so a later plan change has to give the job to one, or a stage-2 proof checked again would wait forever. A possible improvement later: the nightly run records which journey tests actually passed, and the check reads that instead of the test file.
- **The stop is now in the official list.** The build brief's short list of the only times I stop and ask you now includes this war-games go.
- **The pause before the war games is now a real stop.** When the competitive review (T242) is done, you get one message with the review, its plan and the list of P0 items. The war games can't start until you answer. To have some P0 items built first, reply naming them (for example "build P0-1 and P0-3"); they get added as tasks and built and checked before the war games. To start the war games with nothing added, reply exactly "war games go" and nothing else. Any other reply is saved and keeps the war games waiting, so a reply that names items and also says "war games go" won't start them by accident.

## Confirm and pay: how a charge runs and when a pick is let go (T062, D-1424 to D-1428, November 2)

- **What is built.** Each pick has one Stripe payment, made once. Every "Confirm and pay" press is one try with its own key, so a double click or a reload never charges twice, and the server never tries a charge by itself. If a try times out, no new try goes until Stripe says the first one failed.
- **When a pick is let go.** A declined card gives the business 1 business hour to fix it (60 minutes at any hour on an emergency job), and its money contacts get a notice. If Stripe can't be reached for 4 hours, the pick is let go too. Both clocks stop within a minute of your charging switch (or the pause-everything switch) going on, and pick up where they left off. A pick is never let go just because Stripe answered late: if Stripe answers, its answer counts, and a payment Stripe says went through always wins.
- **Monthly limit.** A business can set a monthly fee limit. A press that would go over it charges nothing and ends that pick at once. Reaching the limit exactly is still charged.
- **Not finished yet.** The notice's wording is in (English, Spanish draft), but the step that actually emails it, and the step that offers the homeowner the next quote, come in later tasks. Until then those requests are tried a few times and then set aside as failed (dead-lettered); the later tasks must replay them. Safe mode has no switch of its own yet; the pause-everything switch stands in for it.

## No price lock, tighter payments permissions, and your November 3 package (plan change, D-1494 to D-1499, November 5)

- **No price lock (your call on November 3).** Early joiners no longer get a 6-month price lock. Every business pays the published fee by job size in force when it confirms a pick. The rule (FEE-040) is withdrawn, the sign-up summary and business terms drop the lock sentence, and a new wording rule bans any page, text or document that says joining early locks in prices. The refund wording and the save-card box from the same earlier decision stay. A new task (T244) removes the lock code and keeps the 4-month rule for ongoing services and its $75 cap. No fee amount changes.
- **Payments permissions.** The database let the app change or delete rows in any new payments table unless that table's setup said otherwise. Each table so far did say otherwise, by hand. A new task (T245) makes "add and read only" the default and adds a test that checks every money table's permissions, so a forgotten line fails the build. Every other part of the database has the same loose default; this change fixes payments only and records the rest.
- **Your package.** I read all 86 files. Your decisions are recorded in `docs/reviews/2026-11-03-handoff-zip-review.md` with what happens to each item. The war-game scenario files and the 30% early-quote discount proposal are copied in as inputs for the pre-war-games review, not as tests to run. Certification (ISO 27001, ISO 27701, SOC 2) is listed as a post-launch risk, not a build gate.
- **Parked or open.** Cold-email outreach (your item 9) is parked: no task, no code, and never from the account that sends job emails, whose provider bans cold email. Free first jobs (your item 3) stay as built until you pick a branch. The build keeps running while these changes land; nothing they touch has started.
- **Coming next.** A second plan change adds the national-ready market settings and radius matching you asked for, with the launch market still open (Phoenix metro with a partner, otherwise Lake Havasu City).
- **You can veto.** Any of these. To bring the price lock back, or to have the permissions fix wait, reply on an owner issue; the tasks have not run yet.

## How long a business has to accept a pick, and the license check at the pick (T063, D-1500 to D-1502, November 5)

- **The window.** After a homeowner picks a quote, the business has 4 business hours (8 a.m. to 8 p.m. Arizona time) to accept, counted from when the pick email actually goes out, so an email held back by the daily sending limit doesn't eat into their time. A pick emailed at 7:41 p.m. has until 11:41 a.m. the next day. The 4 hours is a setting: changing it to 3 needs no code change. When time runs out, the pick ends and the homeowner can choose another quote.
- **The license.** The business's license is looked up live once at the pick. If the state site is down, a daily check from the last 24 hours is used; otherwise the pick waits. At Confirm, the stored results are used again with no second lookup, and a paused account, an ended license or bond date, or no fresh Active check stops the Confirm.
- **Texts from the business.** "YES 1042" or "CONFIRM 1042" never accepts or charges anything by text: both get the fee and the Confirm link. After the window ends they get: "Ask Hava: Time ran out to accept job 1042, so the pick expired. You weren't charged. Your quote can't be picked again for this job."
- **Still to connect.** The pieces that call these checks (the Confirm page's handler, the email sender, the license-number lookup and the inbound business text route) are later tasks; they are listed in D-1502.
- **You can veto.** The 4-hour default or the expired wording, by replying on an owner issue.

## National-ready, radius matching, the page pick, the first-quote move, sending the job cards and database permissions (plan change, D-1515 to D-1521, November 5)

- **National-ready (your call, November 3, confirmed November 5).** The product is built so another market is a data change, not a rebuild. The launch market stays open: Phoenix metro if you secure a business partner, Lake Havasu City otherwise. Nothing in the plan names either one as settled. In the war games, Phoenix metro is the stress test (many cities, jobs across city lines) and Lake Havasu City the comparison. The $40 AI cap for the war games stays.
- **What is built now.** Two tasks. T248 holds markets as reviewed data (one market today, Lake Havasu City; a Phoenix metro market exists only as a test setup), the location of each job by its ZIP code's center point (from the Census Bureau's public file, never a street address and never a map service), and each business's travel distance, asked at sign-up beside the towns it serves. T249 then sends a job to every business whose distance reaches it, across town lines, while the licensing and category rules of the job's place still apply. A business that serves the job's town still gets it.
- **What waits for the review before the war games.** The rules that are Arizona or Lake Havasu City only today (the city license list, Arizona quiet hours and business hours, the state license lookup, the 8.6% tax set-aside, the Arizona-only towns) are not changed now. The pre-war-games review (T242) now has to list each one and how it becomes per-market data, and those items come to you with the P0 list before the war games.
- **Worth a look: ZIP codes at the edges.** A business based outside Arizona (say, across the river in California, with an Arizona license) can still sign up: its travel distance just isn't used, and the towns it serves decide its jobs. A homeowner's ZIP that Ask Hava doesn't know (a PO-box-only ZIP, for example) gets asked once more and then the request waits for her; it is never closed for that. Lake Havasu City's PO-box ZIPs can be added by hand to the market file.
- **Worth a look: the job's ZIP code is now stored.** The homeowner's property record held only her town. It may now also hold her 5-digit ZIP code (never her street address), because radius matching needs it.
- **Worth a look: job cards never actually went out (now T251).** While checking, I found that nothing in the app asked the homeowner's ZIP code or sent the job cards to businesses after she approved her card; every piece existed except the step that runs them. A new task, T251, adds the ZIP question (draft wording for the copy panel) and the step that sends each card once, holds business notices overnight, and then texts her that her request is out. It runs before radius matching.
- **Picking on the quote page (T246).** Today the page's final Pick button saves nothing and sends no code, so a homeowner can't pick there. T246 makes it work: the 6-digit code goes to her phone without the page ever seeing the number, and the pick and her terms acceptance are saved together. She can pick, or switch to another quote, until the business confirms. One older page test assumed the opposite, so T246 corrects it.
- **The first quote now moves the request forward (T247).** Today a request with quotes stays "open", so its timer could tell the homeowner "no quotes yet" and close it, "2 YES" by text was refused, and the "your first quote is in" text never went. T247 fixes all three.
- **Database permissions in every other area (T250).** The same loose default fixed for payments (T245) exists in 13 other parts of the database. T250 makes "add and read only" the default there too and adds a test that checks every table.
- **You can veto.** Any of these: the national-ready scope, storing the ZIP code, how unknown ZIP codes and out-of-state businesses are handled, the "pick until the business confirms" rule, or the permissions change. Reply on an owner issue; none of the tasks has run yet.

## Refunds happen once, and bank disputes (T066, D-1542 to D-1544, November 5)

- **One refund per pick.** However many times a refund is asked for, Stripe is asked once. If Stripe says no or can't be reached, you get one alert and it tries again every hour until it goes through.
- **No refund on a disputed charge.** Once a business disputes a charge with its bank, no refund goes out on it; you get one alert instead.
- **Disputes.** Each dispute alerts you and goes in the books once, as the disputed amount plus Stripe's $15 fee. Two days before Stripe's deadline, the evidence goes in on its own only when the business was given the details and tried to call (T191 checks that); every other dispute waits for you to fight it or accept it, showing the $15 extra it costs to fight. If you already sent the evidence yourself, it is never sent again.
- **What the evidence holds.** Only record numbers and times from the charge (Stripe customer, payment, card-terms version, amount, when "Confirm and pay" was pressed and paid, any refund). Never the homeowner's name, phone, address, email or messages.
- **Fraud warnings.** If Stripe warns a charge may be fraud and the details were not yet given out, it is refunded at once; if they were, it is listed for you to decide.
- **You can veto** the "alert once, not every hour" choice for failed refunds. Reply on an owner issue.

## Receipts, the "Why was I charged?" page and the just-under-a-tier flag (T068, D-1557 to D-1561, November 6)

- **Receipts.** Every charge gets an Ask Hava receipt email: "Ask Hava introduction service, job 1042: $25.00.", "Tax included.", a line saying Stripe also emails its own receipt, and a "Why was I charged?" link. It goes to the business owner and every "Confirm and billing" member. If a business has nobody to send it to, you get one alert instead of a lost receipt.
- **The page.** It shows the job number, the quote, the fee and its job size, how the fee basis was set and the refund rules. For a repeating job it says the basis is 4 months of the regular price, and when the $75 cap set the fee it says so instead of claiming the bigger job size.
- **Not connected yet (later tasks).** The parts are built and tested, but nothing sends a receipt yet: the step that queues it after a successful charge belongs in the payments charge code (T132 or T191), and the email step needs Ask Hava LLC's postal-address setting before it can be switched on. Until then no receipt goes. The page also waits on business sign-in.
- **Just-under-a-tier flag (FEE-033).** The monthly review on `/owner/digest` flags a business when at least 3 of its last 10 confirmed quotes are within 5% below $500 or $1,500. It shows how many prices could be checked. An unchosen package or a visit with no fee basis takes one of the ten places without adding to the count. Nothing changes a charge or notifies the business. The two settings are `LAFTLY_FLAG_EDGE_COUNT` and `LAFTLY_FLAG_EDGE_PERCENT`.
- **Not tested here.** That Stripe's own receipt also goes out is a Stripe Dashboard setting, so this build checks only that our receipt says it comes; the Stripe test is a later task's (T132).
- **You can veto** the "one alert, no email" choice for a business with no billing contact. Reply on an owner issue.

## Sharing the homeowner's details after a paid or free pick (T069, D-1562, D-1563, November 6)

- **What a business gets.** Only after the payment clears, or a $0 fee is recorded (free first win, repeat customer, fee-free job type), the business sees the homeowner's first name and job address in its signed-in portal, plus her email only if she chose email contact. It happens once, however many times the payment news arrives. Her phone number is never read for this and never shown.
- **The email and text.** The email says only "Ask Hava: Job <n> is confirmed. Sign in to see the homeowner's details." with a sign-in link. A business that chose text gets "Ask Hava: Job <n> is confirmed. The details are at askhava.com/business." No name, address or email is in either.
- **Emergency jobs without an address.** If the business accepts before she has sent her address, nothing is shared and the system asks her for it again.
- **Not connected yet (later tasks).** Nothing calls the release yet (the payment webhook wiring), the "ask her again" text has no sender yet (intake), and sharing once her address arrives needs the payment check run again. The release email waits for the business email sender.
- **Testing limit.** The safety rules are tested, but no test here can run the full release against the database, because tests are not allowed to make the payment proof. A later setup task has to decide how to test it.
- **Review fixes (D-1564).** The details are now shared only while the pick is marked paid or free, so a refunded, cancelled or no-show pick shares nothing even if a late payment notice arrives. On a regular job the share is recorded before the details are opened, so two payment notices at once can't both open them. If a business has nobody set to get pick notices, you get one alert instead of a silent missing email. On an emergency job she is asked for her address once per pick.
- **Still open (D-1565).** The business portal page can't show the details yet: the release hands them over once and keeps no copy, and the portal needs its own allowed way to read them for a released pick (a later portal task). The sign-in link in the email isn't filled in yet; the email sender has to add it. The system also doesn't yet check that the homeowner on the payment proof is the one on the job; it relies on the payment code making the proof right, until picks store the homeowner on each pick.
- **On emergency jobs** the details are opened to see whether her address is in; if it isn't, nothing is shared, but that look is logged. Two payment notices at the same moment could both look; only one is ever shown.

## Picking on the quote page (T246, D-1602 to D-1606, November 6)

- **What changed.** A homeowner can now pick on her quote page. Pick buttons show while the job is waiting for a pick or for the business to accept (Quotes ready, Awaiting confirm); picking another quote before the business accepts replaces the first pick and tells that business. After the business accepts, no Pick buttons show and the page says the pick can't be changed.
- **The code.** After "Pick" we text her a 6-digit code. Only the picks code reads her number from the vault, every read is logged, and the number never appears on a page, in a log or in an error. A paused request or a number we can't text gets no code and a plain line saying nothing was picked. The daily code limits still hold.
- **The Terms.** Picking stores one Terms acceptance with the pick, both or neither. The Terms text is the homeowner terms file as written; its version is the "Version" line at the top (now 0.4).
- **Draft words for the copy panel (English, then Spanish draft):**
  - "We texted a 6-digit code to your phone. Type it below to finish your pick." / "Le enviamos un código de 6 dígitos por mensaje de texto. Escríbalo abajo para terminar su elección."
  - "We can't text your phone right now, so no code was sent and nothing was picked." / "Ahora no podemos enviarle mensajes de texto, así que no se envió ningún código y no se eligió nada."
  - "You already have a pick, and that business has accepted it. Your pick stays as it is." / "Usted ya eligió, y ese negocio ya aceptó. Su elección se queda como está."
  - "That code didn't match 5 times, so new codes are paused for 15 minutes. After that, press "Send a new code"." / "Ese código no coincidió 5 veces, así que los códigos nuevos están en pausa por 15 minutos. Después, oprima "Enviar un código nuevo"."
  - "We've sent as many codes as we can today. Please try again tomorrow." / "Ya enviamos todos los códigos que podemos hoy. Inténtelo de nuevo mañana."
  - "That code didn't match. You have 4 tries left." / "Ese código no coincide. Le quedan 4 intentos."
  - "That code has expired. Codes work for 10 minutes. Press "Send a new code" to get another one." / "Ese código ya venció. Los códigos sirven por 10 minutos. Oprima "Enviar un código nuevo" para recibir otro."
- **Still open (D-1606).** The "Done" text after a page pick and the business's accept-by time on the result page wait for the accept-window work; the page still says "you can pick another quote" even when there is only one quote, which needs the review page's own task. Also still open: if saving a pick fails, the homeowner needs a new code; a code works for any quote on that job, not only the one she first pressed; the Terms she accepts are the draft (version 0.4) until the lawyer's version replaces it; the "already accepted" line doesn't yet say how to close the job; and the page always texts the code (no voice-call option yet).
- **Your call, if you want one.** The app stops sending codes after 500 in one day across everyone (an anti-abuse limit) and raises an alert. That number is a guess; tell me if you want it lower.

## Pick code by email when texting is off (T095, D-1612 to D-1614, November 6)

- **What changed.** If a homeowner opted out of texts, or texting is switched off, her pick code can now go by email instead, but only to an email she gave in her own text or chat with Ask Hava. An email typed on the quote page never gets a code. The emailed code has the same limits as the texted one: 6 digits, 10 minutes, 5 tries, then a 15-minute wait. And "2 YES" from an opted-out phone still picks, with no text back, once she was already sent the "By picking, you agree to the Terms" line.
- **Still open (D-1612).** Nothing calls this yet. Ask Hava can't yet look up "the email she gave in her own conversation", and the emails themselves (the code email, the Terms email with its Pick button, the "your pick is in" email) aren't written yet. The "Get updates by email instead" choice on the quote page, and showing her approved card and license lines there, were left for a follow-up: each needs parts of the app this task wasn't allowed to change.

## The database-permissions task gets one more try (T250, D-1632, November 6)

- **What happened.** T250 tightens what the app's database login may do to new tables in every part of the database (it should only add and read rows by default, never change or delete them). Its first two tries failed for a reason that was the plan's fault, not the worker's: its one migration touches all 13 parts of the database at once, and an older automatic check forbids a migration from naming any part but its own. The worker wasn't allowed to change that check, so it could never pass.
- **What changed.** T250 is now a "harness" task, the kind allowed to change protected checks, with an Opus reviewer. It adds one narrow exception: a migration in the shared core may name the other parts only if every line in it takes a default permission away. Anything else in that file (granting access, creating a table, changing data) still fails the check, and the check gets planted examples proving that. Nothing gives the app more access.
- **Why not the other way.** Splitting it into 13 small migrations would need 13 free numbers in a gap that has only 7, and would mean renumbering ten later tasks.
- **Nothing needs you.** A third try started on the old plan before this change could merge and will most likely fail the same way. If it does, T250 gets exactly one more try on Opus with the fixed plan; if it somehow passes, nothing more is needed.

## A blind spot in the database-layout check, and a tidier budget check (T252, D-1677, D-1678, November 6)

- **What happened.** One automatic check makes sure each part of the app's database setup only touches its own part of the database. It works by reading the names written in each setup file. T250's third try wrote its file as a small loop that builds those names while it runs, so no name was written down and the check passed it. That try never merged (it failed for an unrelated reason), and it was a fair reading of a rule that never said this was off limits.
- **What changed.** New task T252 (an Opus worker with an Opus reviewer, after T250) teaches the check to refuse any setup file that builds its commands while it runs, unless the file is on a short list in the check, each with a one-line reason. One file is on it at the start: an early one that only stops with an error if the app's database login is missing. Until T252 merges, the reviewer and every task that writes a setup file are told to watch for this (risk R-24).
- **Also tidied.** The stage-5 clean-up task (T126) was set to read the whole simulator folder, which made it too big for one session. It now reads just the three simulator files its check uses. Each task's stored "how much it reads" estimate was refreshed so that check is clean again; for finished tasks only that number moved.
- **Nothing needs you.**

## Masked numbers: two loose ends (T076, D-1680 to D-1682, November 6)

- **The "ran out of numbers" alert.** When every masked number is in use, you get one High alert and jobs start sharing numbers with a PIN. If you mark that alert resolved but have not bought more numbers, you will not get another one while the shortage lasts; the next alert comes only after a job gets a free number again and a later job has to share. So treat "resolved" as "I bought more numbers", not "I saw it".
- **Safety calls to numbers we can't text.** The safety call checks the same list texting uses. A US number whose area code is not in our time-zone table is never texted, so the safety call skips it too. Instead of skipping quietly it now raises a High alert to you, and your emergency alert still fires. Whether the call should dial such a number anyway is your call; until then it does not (the safety call switch is off at launch).
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Masked calls: PINs (T077, D-1684 to D-1688, November 6)

- **PINs.** Each connected job gets a 4-digit PIN. A caller whose phone we don't know must enter it; 3 tries a call, then the call ends and you get one alert. After 2 wrong tries, a phone linked to the business that paid for that job hears the homeowner's first name and street and must confirm before it connects; nobody else hears anything.
- **Daily PIN limit not stored yet.** The 6-tries-a-day rule is built, but the count needs a table a later calls task adds. Nothing is live, so this changes nothing yet.
- **"Who's calling" text waits.** The text telling the homeowner which number the business will call from is written and tested, but adding it touches two files another task owns, so it lands with that task.
- **If a call line fails to open after a business pays,** the business still gets the homeowner's details, and you get a High alert to sort the line out. Nothing reopens the line by itself yet; a later task adds that.
- **Gaps passed to later tasks.** The PIN is worked out from an internal line ID, which isn't secret, so a later calls task must store a random PIN instead. Only the business that paid hears the name-and-street read-back, which holds as long as lines close when a pick ends (the line-closing task, T079). The phone company's caller check comes in a form the voice task (T080) must translate. A security test list needs one new entry for the read-back. The "who's calling" text has no task that owns it now; one needs adding.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Masked calls: closing lines, staff phones, the main-number greeting (T079, D-1694 to D-1698, November 6)

- **Closing lines.** A job's call number now stops working when the homeowner cancels, the business doesn't show, a complaint comes in, or 30 days after it opened. On a cancel the business gets a short note that it doesn't count against them. Nothing calls these yet; the cancel, no-show and complaint steps and a daily sweep come with later tasks.
- **Calls to the Ask Hava number** hear the greeting in English, then Spanish, then the call ends. Nothing is recorded, there's no voicemail and nothing rings through to you. The Spanish wording (with its English back-translation) is in D-1697 for your check.
- **A gap in the plan (D-1695).** A phone linked by a team member other than the owner should work only after the owner approves it. The rule is built and tested, but no task stores the owner's approval yet, and the call answering doesn't apply the rule yet. I've named T148 (store the approval) and T080 (apply it on every call) to close it. Nothing is live, so this changes nothing yet.
- **Unknown staff phones.** When an unlinked phone calls a job line, the owner and billing members get a "phone ending in 1234" email, and if the business chose texts, its main phone alone gets the reply-LINK text. It goes once per job line, so a second unknown phone on the same line doesn't send another. The sending side and the "Link this phone" page come later (D-1696). The 45-minute "call from your main phone" nudge isn't built yet (it needs the call answering, T080).
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Masked calls: relay, the code call, the safety call (T080, D-1704 to D-1708, November 6)

- **711 relay.** Every job-PIN prompt is spoken, waits 10 seconds for digits, is said once more, then the call ends with a spoken goodbye. The 10 seconds is a setting (`ASKHAVA_PIN_WAIT_SECONDS`, 10 to 60). The homeowner hears nothing on a bridged call.
- **Her code call** goes only when she taps for it. It opens "This is Ask Hava LLC", says the code slowly twice, gives the Ask Hava main number to call back and offers "press 1 to hear it again".
- **The safety voice call stays off.** It can only be switched on with your lawyer's written approval recorded and every CALL-022 item in place. When on, it calls once per emergency, within 30 minutes, from a pool number, and "press 9" stops all calls. A person answering clears your critical alert, and the digest lists it.
- **Calling a homeowner from the Ask Hava number** (your portal button, T108) rings your phone, reads you the 911 text, then connects you with the Ask Hava number shown, never yours.
- **Gaps for the plan (D-1708).** The voice adapter can't yet tell Twilio what a placed call should say, and nothing answers incoming calls yet. Both are later tasks' work.
- **The safety call only follows a 911 text (D-1705).** It goes only when the message also matched the 911 list, so "I got a shock from the switch" alone gets no call (the 911 list has no shock words). Adding shock words to the 911 list would be your call. Ordinary words like "sparkling", "shocked by the price" or "la descarga del inodoro" never trigger it. A retried call is never dialed twice, and every answer and key press is logged.
- **Which number your bridge shows (D-1707).** The plan says "the Ask Hava number", but the system can only dial out from a pool number, so your bridge shows a pool number, not the main number. If you want the main number shown, that's a later change. Only you hear the 911 words before it connects you.
- **English only for now (D-1708).** The code call and safety call scripts are English only, since the plan gives only English words. The "slow" voice setting may need a specific Twilio voice to work; that will be heard before Gate C.
- **Business sign-up screens (D-1709 to D-1713).** The first business in a trade sees "You're the first plumbing business so far." instead of "one of 1 businesses". The usual delay before an ROC change shows on the daily list is set to 3 days, a guess you can change (`ASKHAVA_BIZ_LIST_DELAY_DAYS`). One thing to look at: the sign-up says "We don't text or call businesses." while the sign-up code itself can go by text to the record phone; the wording is kept as the plan has it until you decide. The Spanish notice line on the sign-up page is a draft for a native speaker to check, like the Spanish texts.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Showing a paid business the homeowner's details again, and connecting the payment to the release (plan change, D-1739, D-1740, November 6)

- **The problem.** When a payment clears, the system records "shared" first and then opens the details, so two payment notices can't both open them. But if opening the details failed right after that, or the page reloaded, nothing could show them to the business again.
- **The fix (new task T253).** The business's signed-in portal gets its own way to read a released job's details: only the owner or a "Confirm and billing" person of the business that was picked and paid (or got it free), only first name and address (and her email only if she chose email contact), never her phone. Every look is logged. Looking again is not a new introduction: no new fee, email, text or call line. After the 180-day clean-up or "Delete my data", the page says the details were removed. Nothing is copied out of the locked store.
- **Connecting the payment (new task T254).** Nothing yet turned a successful payment into the release. T254 does it: payment clears, the pick is marked paid (or free), then the release runs once. It also retries the masked call line if it failed to open, and tests the failure cases above against the real database.
- **Emergency jobs (new task T255).** If the business pays before she has sent her address, she is asked again at once, and the details go out once the address arrives, without charging again.
- **Still without an owner (D-1740).** The business's Confirm-and-pay page isn't switched on yet, and the homeowner's "contact me by email" choice isn't saved yet, so until a task does that every release uses the masked call line. Both need a later plan change.

## The outside code audit of November 6: what was confirmed and who fixes it (D-1751 to D-1761 and D-1788, November 6)

An outside review (ChatGPT) of the whole repository found twelve issues. Each was checked against today's code before anything was planned; all twelve hold. Thirteen new tasks (nine build tasks, T256 to T259, T261 to T263, T266 and T268, and four harness tasks: T260 for the Stripe test stand-in, T264 for the coverage checker, T265 for the new stage check and T267 for the accessibility test split), plus small additions to four planned tasks (T196, T236, T251, T147), now own them. The release and portal items (A07 and the release part of A08) are in a separate plan change (D-1739). Full list with evidence: `docs/reviews/2026-11-06-repo-audit-dispositions.md`.

- **A product change you should know about: the monthly fee limit is now a hard cap (D-1758).** Before, two "Confirm and pay" presses at the same moment on two different jobs could both get through and take a business past the limit it set (D-1427 accepted that). Now the app holds the business's remaining room for the month while a charge is in progress, so a limit is never passed; a charge that fails frees the room again. Nothing changes in the wording a business sees. If you'd rather keep it a soft guard, the portal and terms would need to say that two simultaneous Confirms can go over.
- **Two first texts at once from a new homeowner** could lose one of them. T256 fixes it.
- **The name scrubber forgot names between texts.** A name she gave in one text could reach the AI in her next one. T257 makes the scrubber remember, with the names kept encrypted in the vault and deleted with her data.
- **Refunds were recorded as done when Stripe had only accepted them.** T258 records what Stripe actually reports (pending, done, failed, canceled); if a finished refund later fails, the ledger adds a correcting line rather than changing history (FEE-028 gains that one entry type).
- **Stripe's refund, dispute and fraud-warning notices reached no code**, and **no page served the Confirm step** (and the site's strict security header would have blocked Stripe's card form). T259 to T261 build these, with the Stripe allowance only on the Confirm page.
- **Masked-call PINs** were worked out from an internal ID and the 6-tries-a-day limit was kept nowhere. T262 gives each line a random PIN and stores the tries.
- **A business whose public-record phone changed** could get its new code request treated as a repeat of the old one. T196 now covers it.
- **The daily AI-call cap** could be passed by simultaneous calls. T236 now reserves each call first.
- **The coverage check passed when a measurement was missing**, and the overall floor was still zero. T264 fixes the checker and sets the floor from a real measurement.
- **A register of every hand-off between parts of the system** (`docs/integration-closure.md`) now lists 36 of them, and T265 makes a stage unable to finish while a security, money or privacy hand-off has no live owner.
- **The sign-up consent box and welcome emails (D-1715)** now have an owner, T268: a business can no longer be activated without its written consent recorded. **The accessibility test file** that every page task may now edit (D-1772) is split by T267, so page tasks edit only a data file and never the checks.
- **Still without an owner (not security, money or privacy):** wiring the AI writer into intake (D-990, D-1198). They are open rows in the register for the next plan change.
- **The homeowner's "email me" choice at the pick was never saved (D-1761).** So a business could only ever reach her by masked call. T266 saves the choice, and her email only in the encrypted vault. The "job confirmed" email to a business now carries a signed link that opens sign-in for that person (T147, T269).
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Every new page adds its own accessibility check entry (plan change, D-1772, November 6)

- The accessibility check fails any page that has no test entry, but only the task that first wrote that test list was allowed to edit it, so the business sign-in task (T084) couldn't add its page and failed. Now any task that adds a page adds its own entry (fake data only) and may not remove or loosen anyone else's. T084's next try picks this up.

## Photos on job cards (T091, D-1794, D-1795, November 7)

- A photo goes on a job card only after our own server checks it, strips its hidden data, re-saves it, and the homeowner confirms it shows no person and no house number. No photo goes to the AI until the zero-retention agreement is signed and the privacy policy says the AI looks at photos.
- After that, two separate AI checks look for faces, plates and readable text. If either one flags anything, the photo stays off the card (we don't blur it in this version). A request with no photo goes out the same way.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Deleting old homeowner details (T092, D-1799 to D-1803, November 7)

- Every day the system looks for finished requests. 30 days after one closes, its photos are deleted. At 180 days the homeowner's name, email and address are erased; her phone number stays locked, only as proof of her texting permission and opt-out. At 3 years the request's answers are deleted. Money and audit records are never touched by this.
- An open bank dispute or an open complaint pauses the 180-day erase; it is checked again each day. Because we don't record how a dispute ends yet, a dispute counts as open until 90 days after its evidence was due.
- "Delete my data" erases the same details and the photos at once and tells the person we keep the phone number, locked, for 5 years.
- Not done yet, and no task is planned for it: deleting the scrambled photo files from storage and asking Twilio to delete message bodies after 31 days. Both need new connections to those services that no task in the plan builds yet; the runner should add one. Until then the photo files stay in storage, scrambled, with no link that can open them.
- A choice for you to know about: a complaint pauses the 180-day erase only while its 5-day reply box is open. We don't record whether a complaint was resolved, so one still unresolved after the box closes no longer pauses it.
- A person's details belong to her, not to one request: a pause on any of her requests keeps them, and a request that never became a job (turned away or abandoned) is erased 180 days after it ended. If a purge keeps failing, you get an alert.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Texting switched off or a suspended number (T096, D-1804 to D-1808, November 7)

- When homeowner texting is off or the texting number is suspended, homeowner updates go by email and the quote page; anyone with no email goes on your call list, whether you switched texting off or the number was suspended. A business with no email only sees the portal; Ask Hava never calls a business.
- No second number is ever used. After Twilio says the number is back, texting stays off until you switch it on, and you can't switch it on before then.
- An emergency message while texting is off or suspended always raises a critical alert and turns the site banner on. The safety voice call goes only during a real suspension (including after Twilio says the number is back but before you switch texting on), only while you have turned that setting on, only for her own message sent after the suspension began, at most once per homeowner per suspension, and never to a number that opted out.
- The toll-free backup can be set up only after a refused homeowner campaign is recorded and you give the go; it is refused while the number is suspended and never carries business messages.
- Not done yet, and no task is planned for it: saving these switches and the suspension in the database with their owner-portal buttons, the safety email itself, turning the site banner on, and the wiring that runs this on each incoming message. The runner should add a task.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Check-ins after a job connects, problem reports and the feedback request (T097, D-1809 to D-1811, November 7)

- After a business is connected, the homeowner is asked how it went 3 days after the business gets her details (or 3 days after the earliest visit date, if that is later) and again at 14 days. She can answer DONE, NO, PROBLEM, LATER, ONGOING or OTHER, in English or Spanish.
- LATER waits for the 14-day check-in. ONGOING (a regular service has started) and DONE finish the job, and only then is she sent one request for private feedback. OTHER (she hired someone else) closes the job without counting it against the business.
- A PROBLEM reply closes the job and gets the "the Ask Hava owner reads every problem report, usually within 7 days" text. It goes on your weekly list with her message, or on your 9 a.m. / 3 p.m. push if it has a safety word like "stole", "unsafe" or "threat". No fee changes because of it.
- If a job goes back to quotes (she said the business never reached her) and she picks again, the new business gets its own 3- and 14-day check-ins; the old ones are dropped. ONGOING counts the same as DONE, and a PROBLEM at 14 days is listed for you just like one at 3 days.
- Not working end to end yet: the check-in and feedback texts still need their wording added by a later task, the problem reply text exists but the sending code doesn't list it yet, so she won't get it until a later task adds it, and the release and the incoming-text route still need to call this code. The runner has the list.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## When a business can't reach the homeowner (T191, D-1814 to D-1819, November 7)

- If the business still hasn't called 24 and 48 hours after it got her details, it gets a reminder with the calling hours (8 a.m. to 8 p.m. Arizona time, any hour on an emergency job).
- After the business's first call that nobody picks up, she gets one text: "<business> tried to call you about request <n>. Call them back on <masked number>." It should wait until 8 a.m. unless the job is an emergency; the sending step that holds it is not wired yet. If her number can't be texted (she opted out of texts), no text goes and the business can't get the refund, because the email copy of that text is not built yet (D-1819).
- At 96 hours the refund rule is checked. If the business made 2 calls at least 3 hours apart in the calling hours within 72 hours, nobody picked up, she was told, and she didn't say DONE or PROBLEM (or YES to "Did <business> email you and agree a time?" when she chose email), the introduction fee is refunded, the job closes and the masked line closes. If Stripe fails the refund or the charge is disputed, nothing closes and no email goes until the refund goes through. Every decision email tells the business which condition was met or missed and points to "Ask about a charge".
- If a business placed no call at all in 72 hours (call contact), the job goes back to her quotes and the business is a no-show (no refund). For email contact it waits for her 3-day answer; a NO does the same.
- A bank fraud warning on a charge whose details weren't released yet refunds it, ends that pick and puts her quotes back; a released one waits for you. A dispute's evidence goes in by itself only when the details were released and the business made a call (or the card was 3-D Secure checked); every other dispute waits for you.
- Not built yet: her text "<business> couldn't reach you. Text us any time to start again." and the 72-hour "Did <business> email you and agree a time?" question. Adding a new homeowner text also means listing it in a file this task could not touch, so a follow-up task does both. That question will say "Text back YES or NO" instead of the spec's "Reply YES or NO", because a safety check stops any homeowner text that looks like a consent reply. Only the verb changes.
- Not working end to end yet: the worker tasks that call these steps at 24, 48, 72 and 96 hours, and the dispute and fraud-warning webhooks, still need wiring. The runner has the list.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## The private feedback page (T230, D-1820 to D-1823, November 7)

- After a job is Done, the homeowner can open a private feedback page from her link. She writes to Ask Hava in one box. One box, unticked, asks: "Ask Hava may show what I wrote on askhava.com with my first name and town". Everyone gets the same page and no reward.
- Only ticked feedback can ever go on askhava.com, and a bad review is shown like a good one. A ticked one comes off only for another person's personal details, abuse or discrimination, being believed fake, or being off topic, and each removal is logged with its reason. Feedback from you, a relative of yours or a business is never shown.
- Not built yet: the text that sends the link, the askhava.com section that shows the feedback, and your owner-portal buttons to remove one or mark who wrote it. Also not yet: the words a homeowner types are kept as typed, so they may hold her own contact details, and neither the 3-year purge nor "Delete my data" removes them yet; a later task adds that. The runner has the list.

## The second outside code audit: what was confirmed and who fixes it (plan change, D-1835 to D-1845, November 7)

A second outside review of the whole repository found eight issues and listed some known gaps. Each was checked against today's code (with the unreachable-refund work, T191, now merged) before anything was planned; all eight hold and none was rejected. Thirteen new tasks (T270 to T282) now own them. Full list with evidence: `docs/reviews/2026-11-07-second-audit-dispositions.md`.

- **The unreachable-homeowner refund** (T282, T270): it judged calls by when they ended instead of when they started; it could close a job and email "your fee is refunded" while the refund was still in progress at Stripe; and a fee-free introduction's no-show left the pick marked connected. The call's start is now recorded the moment the call reaches Ask Hava's phone line (T262, T282). If that record is ever lost, the call's end time is used and the call still counts toward the refund, since a lost record is Ask Hava's fault, not the business's (D-1836). T271 and T281 wire the call log, the 24/48/72/96-hour steps and the bank fraud warning, which nothing ran yet.
- **Business sign-in** (T272, T280): several sign-in requests at the same instant could get past the 5-links and 5-wrong-codes limits. T272 makes each one take a numbered slot. T280 serves the sign-in pages and refuses to start without the phone-code step.
- **Photos** (T273): a photo could be opened in a way that let its "who opened this" record be undone. Fixed before any photo page exists.
- **Deleting old homeowner details** (T274, T275, T276): the 180-day purge could clear the details of someone who had just sent a new request; stored photo files and Twilio's copies of messages were not deleted yet; and the local file store could be changed by two saves at once. All three now have owners.
- **Storage keys (D-1841):** the photo folder in the file store gets its own key that can read, list and delete, so old photos can actually be removed. The backup and audit-stream folders keep the write-only key with versioning and object lock, exactly as before.
- **Problem reports** (T277, T278): a PROBLEM reply's words were never kept anywhere, so your weekly list couldn't show them. T277 keeps the scrubbed words (owner-only, 30 days) before the text is acknowledged; T278 adds the check-in texts and schedules them.
- **Texting switched off or suspended** (T279): the switch, the suspension and the site banner are now stored, and an emergency while texting is off raises the alert and emails her. You record a Twilio suspension in the owner portal, since Twilio tells you by email, not automatically.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Business notices by email or text (T147, D-1825 to D-1829, November 7)

- Business notices now go by email unless texting is set up.
- Texts start only after you turn on business texting. Even then, a text goes only to phones with the text box ticked. Everyone else gets the email.
- Notices due overnight wait until 8 a.m. Arizona time. The email and the text then go out together, and a job card's 24 hours to quote start at 8 a.m.
- The "job is confirmed" and "card didn't go through" emails (the text now says "Your payment didn't go through", D-5266) carry a sign-in link made for that one person, good for 7 days. No homeowner details are in any email or text to a business.
- Job card emails have no photos, just a link to the job page in the business portal.
- The "Sent to N businesses" count leaves out any business whose card email bounced.
- Not built yet: the worker doesn't run these notices yet, the unsubscribe link in card emails, and Spanish business emails.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## The third outside code audit: what was taken, what was declined (plan change, D-1866 to D-1873, November 7)

A third outside review of the whole repository was checked finding by finding against today's code. Eight new tasks (T283 to T290) own what holds. Full list with evidence: `docs/reviews/2026-11-07-third-audit-dispositions.md`.

- **Worth your look: a fee-mode switch after a pick (D-1871).** If you switch between size tiers and a flat fee while a pick waits for the business to confirm, that pick can't be confirmed: nothing is charged, the business sees that the fee terms changed after the pick, and the pick ends with no fee and doesn't count against the business, so the homeowner gets her other quotes. The fee fixed at the pick is never re-priced. The rules never covered this window, so I decided it; say if you'd rather, for example, block the switch while any pick is waiting.
- **The amount charged** now has to match the fee stored at the moment of the pick, checked inside the payments code itself before Stripe is called (T287).
- **Build checks:** a change to the Terms or the fee and catalog files now runs the full tests before it can merge (T283); a test proves every listed page and webhook is actually connected (T284); and when a task finishes without a file it was supposed to create, it shows up on the status page in the same cycle (T285).
- **Smaller fixes:** every request now has a 60-second limit (T286); a Stripe charge the nightly check can't match is kept and retried until it is, with an alert after a week (T288); one test that failed once at random is made reliable without loosening it (T289).
- **Declined:** the audit's "rounding bug" on recurring price ranges. The code already rounds exactly the way your rule D-033 says, once at the end; changing it would change the rule. T290 adds worked examples at the $500 and $1,500 edges so nobody "fixes" it later (D-1874).
- **The fee setting is now stored in one place** (T287): when you switch between tiers and a flat fee, the payments code records it, and everything else reads it from there.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**
- **A business can see a released homeowner's details again** (T253): the owner or a "Confirm and billing" member of the picked business can reopen the first name, address and (if she chose email) email of a paid or free pick, read fresh from the vault each time and never stored; anyone else gets the same "not found", and after her data is purged the page says the details were removed. The page itself comes with T085 (D-1739, D-1891 to D-1895; the end-to-end test waits on a paid-release API, D-1895).

## Your owner sign-in (T086, D-1917 to D-1921, November 8)

- **How you'll sign in:** your password (at least 15 characters, checked against a list of passwords known from breaches) plus a code from an authenticator app or a passkey. You stay signed in for at most 12 hours, and 30 minutes without using the page signs you out. Refunds, the AI switch, fee mode, settings, the Stripe-answer record, data export and the safety-call switch each ask for a fresh code or passkey if your last one is more than 5 minutes old. There is no "reset by email".
- **Paper recovery codes:** the first setup gives you 10 one-time codes to write on paper and keep away from your password manager. A code works in place of your app only after you have added a second authenticator or passkey, so set up a second one soon after the first sign-in.
- **Worth your look: the first setup (D-1918).** The rule says the setup runs in the release step, but that step can't take your password and its logs would keep your codes. So you run `server bootstrap-owner` once yourself, in your own terminal, with the one-time token set as a host variable, and delete that variable right after. It refuses to run a second time.
- **Worth your look: the authenticator secret is stored as is (D-1917).** Anyone who could read that database table could make your codes. Encrypting it with the vault key is a later change.
- **Not built yet:** the owner pages aren't served yet; the page that adds a passkey comes with your settings page.
- **Worth your look: no lockout on wrong passwords yet (D-1917, D-1921).** The limit on repeated tries belongs to the rate-limit task (T089), so the owner sign-in page must not go live before that task covers it.
- **Worth your look: the setup token is only a check that one is set (D-1918).** It isn't compared with anything; what really protects the setup is that only the migration database login can create you, and only once. Delete the token variable by hand after the setup; nothing checks that for you. When you type your password into the setup in a terminal, it isn't shown.
- **After a recovery code:** signing in with a paper code works, but refunds and settings still ask for your app code or passkey (D-1917). Changing your password signs out your other devices.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## The name becomes a setting, so a rename is one file (plan change, D-1932 and D-1933, November 8)

You said the name may change from Ask Hava (likely to Laftly) before launch. Nothing is renamed now: every text, page and email still says Ask Hava.

- **What changes.** Five new tasks (T291 to T295) put the name, the short name texts start with, the company name, the web address, the email sender and the card-statement name in one file. Every text, email, page and call reads them from there, and so do the build's own checks. A test sets the name to a made-up one and proves it shows up everywhere and "Ask Hava" shows up nowhere.
- **What a rename will still need by hand.** The legal documents (Terms, privacy policy, the card authorization) keep naming Ask Hava in plain words: a new company name means a new version a lawyer should read, so the build fails on purpose after a switch until they are rewritten. Outside the code: the domain, the email sending domain, the name Stripe prints on card statements, and the texting registration.
- **Kept from coming back.** A new check fails the build if any later task writes "Ask Hava" into customer-facing code instead of using the setting.
- **Timing.** The first of the five tasks is the next one the build starts, so the check is in place before anything else is written; a few queued tasks that edit the same files wait for the later four. Changing the name itself later needs a reviewed plan change with its own logged decision.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.** Tell me when you pick the name; the copy rewritten for it comes after the build.

## The authorization check over every page and actor (T088, D-1945 to D-1948, November 8)

- **What it proves.** A test reads every web address from the code and tries each one as six made-up people (no one signed in, two homeowners, two businesses, you). Each gets exactly the yes or no it should; one homeowner's quote or feedback link never opens another's job; no push-alert app is built.
- **Only partly met: "every refusal is logged".** Refused form posts are logged as security events. Two kinds are not yet: a forged webhook (Twilio or Stripe) is only a plain log line, and a person refused at the homeowner or business door leaves no record. Named to fix them: T256 (Twilio), T259 (Stripe), the tasks that open the homeowner and business pages, and T204 (security alerts) checks it all before it is done.
- **Known limit.** Homeowner-to-homeowner separation is proven for the quote and feedback links only; the homeowner portal's own pages are not open yet and get the same check when they are.
- **Nothing needs you.**

## Rate limits (T089, D-1950 to D-1952, November 8)

- **What was built.** Limits on how often one phone, one visitor address, one business or everyone together can do something: 5 new requests per phone per hour, 40 new requests an hour in all (a burst of 100 fake requests is mostly refused and sends you one High alert, not 100), and limits on sign-in links, code tries, code texts, your owner password tries, business sign-ups (50 a day) and quote submissions. Your passkey sign-in is never limited, so you can't be locked out by someone guessing your password.
- **Not switched on everywhere yet.** The limits are ready, but the pages and the text line that use them belong to other tasks. The text line that takes homeowner requests is already live in testing and does not apply the per-phone limit yet; T256 adds it. The portal pages are not open yet and must apply theirs when they open.
- **Small gap.** Code texts sent from the portal and code texts sent for a pick each have their own daily total, so the "too many code texts today" alarm watches two counts, not one combined count.
- **Nothing needs you.**

## Email action links (T148, D-1955 to D-1959, November 8)

- **What was built.** Every action a business used to do by text keyword now has a secure link for its emails: Quote, Confirm, Hold for 2 more hours, Away, Pause, Resume, Busy for 1 to 60 days, Link this phone, Approve and Ask about a charge. Each link works for one person and one job, once, and only until its time ends. Opening a link only shows the page; nothing happens until the button is pressed. A "Cards and quotes" member gets no Hold, Confirm or Pause link. Replying to an email never does anything but the automatic reply or a help request.
- **The quote form** shows the business its fee if picked, with the basis, before it sends; asks every quote fact; fills in last time's answers for the same job type; and offers the optional "minutes this quote took", stored only for your pilot scorecard.
- **Not switched on yet.** The pages are ready but not served; the emails that carry the links, the Confirm code step and storing a "Busy" setting come with the tasks that open the business portal (D-1958).
- **A gap in the plan (D-1958).** "Ask about a charge" opens a help request with the charge, but not yet with the business's own question: nothing stores that message yet, and the queue only carries record numbers for privacy. The task that serves that page has to store the question first. Nothing is live, so nothing is lost today.
- **Also waiting (D-1957).** The quote form's price box and the handyman's "under $1,000, no permit" box sit beside the price, so they come with the task that serves the form. A "per visit" recurring price shows no fee yet, because the form doesn't ask how often the visits are; guessing weekly could charge the wrong amount.
- **Nothing needs you.**

## Open-cards email, missed-cards email and the notice log (T198, D-1992 to D-1995, November 8)

- **The open-cards email** is decided and worded: at each person's chosen time (5 p.m. unless they chose), only with a job request that still has at least an hour left or a pick waiting, never to a paused or busy business. A waiting pick comes first and goes in the subject.
- **The missed-cards email** on the 1st follows the rule: at least 3 requests last month and at least half closed before a quote. The words are the spec's.
- **The notice log** on each job page shows when each notice went (or "held by quiet hours"), what the mail server said, when the link was first opened ("may be a mail scanner") and when the business quoted or confirmed. It never shows homeowner details, and another business can't open it.
- **Not switched on yet (D-1993, D-1994).** Nothing sends these two emails yet. The email system can only send its fixed set of messages, so a later task adds one that can carry a list. The owner's off switch for the missed-cards email isn't stored yet either.
- **A test-plan fix (D-1993).** The test plan's example lists a request ending at 5:30 p.m. in the 5 p.m. email, but the rule needs an hour left. The test uses 6:30 p.m.; the plan's example should change.
- **Nothing needs you.**

## Emergency emails at any hour (T150, D-2008 to D-2012, November 8)

- **What was built.** EMERGENCY job cards and picks by email with an "EMERGENCY" subject and first line; each person's "Emergency emails at any hour" switch with a test emergency email and the question "Did your phone alert you with Do Not Disturb or Sleep on?"; the after-hours tick only while the owner or a "Confirm and billing" person has the switch on and a Yes under 90 days; the tick removed (owner emailed) when the last such person turns it off, answers No or is removed; suspended after two unvisited night cards until a new Yes.
- **Review fixes (D-2012).** Turning the switch off and on again needs a new test before a Yes counts. Only the owner's or a "Confirm and billing" person's Yes ends a suspension. The owner's email says whether the tick was removed or suspended.
- **Passes only at function level (D-2010, D-2011).** The tests for EMERGENCY cards (TD-CARD-09) and "after-hours cards go as soon as the ZIP is in" (TD-INT-31) check the functions, not the whole path: the email sender still holds every notice at night, the homeowner's night count still uses the old count, and nothing yet turns a released emergency job into cards. Later tasks wire these.
- **Known gap.** At night, emergency cards and picks go only to each switched-on person's sign-in email, not to the backup address they verified (PICK-037, BIZ-043). The task that wires the email sender should add the backups.
- **Nothing needs you.**

## Paid and free picks now release their details (T254, D-2013 to D-2016, November 8)

- **What changed.** When Stripe tells us a payment went through (signed and checked again with Stripe), or a $0 decision is on record (a free first win, a repeat customer or a fee-free job type), the pick becomes paid or free, the business gets the homeowner's first name and address once, and the masked call line opens. A pick that was cancelled or expired first gets nothing.
- **Recovery.** If something fails halfway (the server restarts, the contact store cannot be read for a moment), Stripe sends the event again and the release still happens exactly once; the business sees the details in its portal. If the masked line cannot open, it is tried again in the background, and a line closed after 30 days is never reopened.
- **Settings for the test and live projects.** The webhook needs `ASKHAVA_STRIPE_WEBHOOK_SECRET` (from Stripe's dashboard, at the account checkpoint) besides the Stripe key and account already listed; the worker needs the Twilio settings for the line retry.
- **Known gaps (D-2015, D-2017).** The job itself does not yet move to Payment pending or Connected; the payment's ledger line is still added only by the nightly reconcile; a repeated Stripe event is not yet skipped by its event ID (the release stays once); every release is a masked call until the homeowner's call-or-email choice is stored; an emergency job waiting for its address is not re-released when the address arrives. If a business pays but the job has no homeowner request on file to take her contact from, nothing is released and nothing retries it: one high-priority alert is raised and the pick stays paid with no details shown until someone acts on the alert (D-2017).
- **Nothing needs you.**

## The homeowner journey in a browser, stage 4 (T098, D-2029 to D-2032, November 8)

- **What runs now.** A fake homeowner's first text ("AC blowing warm air") reaches the app the way Twilio sends it, gets the consent text once and no 911 text; her quote page shows both quotes in the order received; she picks quote 2, goes back, picks again, types a wrong code and then the right one, chooses a masked call, and lands on the result with focus on its heading. "I smell gas" gets the 911 text and the consent text once each; "pipe burst" and "AC died, 92 inside" get no 911 text; STOP sent after the quotes arrive gets one confirmation and nothing after, and her job and quote page carry on. The same pages are walked by keyboard alone and scanned with axe at phone, tablet and desktop widths: no problems.
- **Closing checks.** No text twice, no charge, an audit row for every status change, and her phone number appears nowhere in the database outside the sealed vault or in the server log.
- **Not reachable yet (D-2030).** Nothing sends queued texts to the carrier yet; the conversation stops after the consent text; Spanish conversations cannot be switched on; and the paid release cannot be shown end to end, because the Confirm page is not served and the fake Stripe leaves out a field ("live mode") the app now insists on. That last one needs a small fix to the fake Stripe in a harness task. The full journey is T222's.
- **Also not reachable yet (D-2032).** After STOP the pick code should go by email, but the quote page always sends it by text and the conversation never asks for an email yet; and the app's record of queued texts cannot show that the 911 text went before the consent text, only that both went once.
- **Nothing needs you.**

## The monthly fee limit is a hard cap (T263, D-2081 to D-2083, November 9)

- **What changed.** A business's monthly fee limit can no longer be passed by two presses at once: each charge reserves its fee before Stripe is asked, a failed charge frees it, a paid one keeps it, and a charge that goes through after midnight on the 1st counts in the month it was pressed. Exactly at the limit is still charged. Changing a limit can no longer leave the business without one.
- **Review fix (D-2083).** A charge waiting on the bank's approval also holds its fee while its card-fix window runs, because the bank can still approve it; without this, a $100 limit could reach $125.
- **A test-plan fix (D-2082).** The test plan (TD-FEE-46) says that after the first charge fails "a later press on the other pick then charges", but that other pick has already ended over the limit. The test uses a third pick; the plan's wording should say "another pick".
- **Nothing needs you.**

## The 180-day contact purge can no longer lose a new request's details (T274, D-2150 to D-2152, November 9)

- **What changed.** The purge that clears a homeowner's name, email and address 180 days after her job closed used to check "is anything else of hers still live, is anything held?" and then clear in a separate step. A new text from her, or a dispute or complaint hold, landing in between could lose its details. Now the check and the clear happen together, under locks that new requests and holds also wait on, so whichever comes first wins cleanly.
- **A hold still on its way counts.** If the task that would place a dispute or complaint hold has not finished yet (or failed), the purge keeps her details and queues itself to try again an hour later, and keeps doing so until that task has finished (D-2153; an earlier version of this change kept the details for good instead, found in review).
- **One wide edge (D-2152).** A complaint hold event that fails for good now pauses every contact purge until it is cleared, because that event does not say which job it is about. That errs on keeping details. A later task should add the job to that event so only her purge waits.
- **One known gap (D-2154).** A reply to a request that never got a job, arriving in the very second its 180-day purge runs, may not be seen, and her name, email and address would be cleared (never her phone). The fix sits in a file this task may not change; it is listed for a small follow-up task.
- **Speed (D-2153).** The "is a hold still on its way" check reads the whole task table. It now runs before the purge takes its lock, so it no longer slows holds or other purges; an index that makes it fast is listed for a small follow-up task.
- **Nothing needs you.**

## Texting off or suspended: what happens to an emergency (T279, D-2185 to D-2189, November 9)

- **What it does.** You can switch homeowner texting off and record a Twilio suspension (and the restore) from the owner portal once T108 builds the pages; both survive a restart. While texting is off, suspended, or your texting or "all" pause is on, a homeowner's emergency text raises a critical alert for you, turns the site's "Texting is temporarily unavailable" banner on (only you can turn it off), and puts her on your call list. Nothing is texted.
- **For now, everyone goes on your call list.** The safety email needs the mailing-address footer every email carries, and no setting holds it yet, so the worker puts each homeowner on your call list instead, even one with an email (D-2186). The list shows only who she is by ID, nothing she wrote.
- **The email's wording is a stand-in.** When the email path is turned on, it reuses the "a text to you didn't go through" email with the safety text inside. That opening is wrong for a safety message; a copy-panel task (WORD-029) should write a proper one before it is used (D-2186).
- **Someone who opted out of texts** still gets the banner and the follow-up (email or your call list), never an automated call (D-2189).
- **One known gap (D-2188).** The intake step still writes its usual replies into the text queue while texting is off. They are never sent while it is off, but they must not go out late once texting is back; a small follow-up task is listed for that.
- **Nothing needs you.**

## The fee fixed at the pick is stored and checked before any charge (T287, D-1871, D-2210 to D-2212, November 9)

- **What changed.** When a homeowner picks, Ask Hava now stores the introduction fee by job size for that pick, worked out from the chosen quote alone. A "Confirm and pay" press must ask for exactly that amount, for that business and job, or nothing is charged and Stripe is never called.
- **A fee-mode switch after a pick.** If you switch between tiers and flat after a homeowner picked but before the business confirms, that pick is refused at Confirm with no charge (D-1871). A pick made after the switch still needs the business to accept the new card authorization first (D-072). If the business already passed the check when you switch, its charge goes through at the stored fee and is recorded.
- **One known gap (D-2210).** Jobs do not yet store their category and job type, so for now every pick is priced with the default category facts: the $25 visit fee size, no fee-free job types and the $75 recurring cap. A quote with packages (tiers) can't be picked until the homeowner's package choice is stored. This matches every category shipped today, but a fee-free job type would still be charged until a later task stores the job's category.
- **Nothing needs you.**

## The code review of the merged code (plan change, D-2620 to D-2630, November 10)

- **What it found.** Three separate reviews read the code already built for payments, privacy and texting. The main points: a paid charge is never written into the books, so a repeat customer would be charged twice and no Ask Hava receipt goes out; a won bank dispute stays booked as lost; a homeowner who writes "This is Bob, stop texting me" is not opted out, because the name filter swallows the word "stop"; no part of the app actually sends the queued texts yet, and nothing re-checks quiet hours at the moment of sending; START with a request still open gets no consent text; CANCEL does not pause a job; a few ways of writing a gate code, a street address or an email slip past the contact filter; and photos would become unreadable after a key change.
- **What changed.** Nine new tasks (T350 to T358) plus additions to T132, T261, T204 and T299. One review point was dropped because an earlier decision already covers it.
- **Choices made for you:**
  - **A won dispute** is recorded as two returns in the books: the dispute amount and the $15 countering fee. Stripe's own $15 dispute fee stays as a cost: Stripe returns only the countering fee on a win.
  - **A text queued while texting was off** is never sent late once texting is back (an opt-out confirmation never goes later than 5 minutes).
  - **A homeowner who opted out and writes again** gets at most one email a day if one is on file; otherwise she is counted in your weekly digest.
- **Second round (D-2631 to D-2641).** A review of this plan change fixed tasks that could not be built as written (split into more, smaller tasks: T359, T360), and a second batch of code review findings added tasks T361 to T367 and additions to T272, T295 and T347. In plain words: a homeowner's pick is tied to the business she reviewed, even if the list reorders; the quote page's live updates and other page scripts will actually load; the pick's code step gets the same limits as sign-in codes; businesses get a working "confirm it's you" step for team, billing and address changes; smoke-alarm, sprinkler and wall-removal jobs never go to handymen however they are worded; a "not under the sink" answer is no longer read as "under the sink"; a text is never sent twice (if the app can't tell whether a text went out, it does not resend it, it sends the email copy for important texts and alerts); stuck job timers and stopped clean-up runs now restart and alert.
- **Nothing needs you.**

## Code review batch 3: business sign-up and licenses (plan change, D-2700 to D-2710, November 11)

- **What it found.** A review of the business sign-up and catalog code found: pest, septic and home-inspection businesses, and handymen, could never tick their own job types; a business that changes a phone number would keep getting texts at the new number without agreeing to them; a business could say yes to after-hours emergencies at sign-up with nobody set up to get the emails, and homeowners at night would be told it takes emergencies; a category you switch off in settings would still be offered at sign-up; and license changes on the state lists are never applied (nothing runs the daily lists yet).
- **What changed.** Eight new tasks (T368 to T375) plus additions to T251, T301, T302 and T329.
- **Decided for you:** a business paused because its license no longer covers any job type starts getting cards again on its own as soon as it ticks, on its new Job types page, a job type its license covers, unless another pause still applies (complaints, a pest license reported wrong) or it had paused itself first, in which case it stays paused (D-2711, D-2730). This answers the earlier open question (D-2596); tell me if you want it different.

## Code review batch 4: stand-ins that were kinder than the real vendors (plan change, D-2760 to D-2770, November 11)

- **What it found.** The fake Twilio, Stripe, Resend and AI services used in tests accepted things the real ones would refuse or handle differently, so tests passed where the real thing would fail: the AI request uses two schema words Claude's API does not support; texts never ask Twilio for delivery reports; calls carry no instructions for what to say; emails Resend skips for an earlier bounce count as delivered; a 3-D Secure card may stall; a late refund retry or a card-network inquiry would be recorded wrongly; a resent code can hit Twilio's attempt limit and show an error.
- **What changed.** Seven new tasks (T376 to T382), and additions to T108, T110, T122, T129, T131, T132, T133, T137 and T298. Each fake is made to behave like the real vendor, and each sandbox task checks the vendor's real answer before launch.
- **Your setup, later (account checklist, T122).** (1) In Twilio, the incoming-text webhook gets a retry setting (Twilio's "connection override") and a fallback address, because by default Twilio does not resend a text when the app answers with an error. (2) Twilio Verify's email codes need a Twilio SendGrid account connected to the Verify service. SendGrid would then see the email addresses codes go to, so it joins the list of providers in the privacy notice.
- **Decided for you (D-2769).** Email codes stay on Twilio Verify, as the spec says. The alternative is sending email codes through Resend, which you already use: no new account, but the app would hold the codes itself and the spec line would change. Tell me if you prefer that.
- **Known gap (D-2763).** If the database is down for longer than Twilio's retries last, a text sent to Ask Hava in that window is lost. Storing every text before handling it would close that; it is not planned now.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## A shorter path to the finish: stage-6 steps that waited for no reason (plan change, D-2821, November 11)

- **What it found.** Several stage-6 steps were lined up one after another only by habit: the Stripe sandbox check waited for the Twilio calls one, the real-Claude connection and the 3-second reply limit waited for the whole test-site run, the security scan waited for the real-AI test, the AI-call limits waited for the money war game (they still wait for your war-games go, as does wiring the AI into texts and web chat), and the no-safety-number check waited for the final audit. None of them uses anything the step before builds.
- **What changed.** Those waits are removed; each step still waits for what it really needs (the sandbox setup, the account checkpoint, the test site). The Twilio calls, email and license sandbox checks stay in a row, and the two Stripe refund and dispute fixes come after them, because each adds to the same pretend-vendor file; four of them now own that file, which they needed and did not have. The pre-war-games review still sees the AI-call limits as planned rather than built, as before, because they wait for your go and the review comes before it. The test-site run of the four journeys still waits for every sandbox check, and the first war-games round still waits for the money run. The longest remaining chain of steps drops from 66 to 59.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Brand switch: the last brand words in the texts get an owner (plan change, D-2843, November 11)

- **What it found.** The step that proves the brand name can be switched in one place (T295) stopped because three files still spell out "Ask Hava": the two files that hold every text message (English and Spanish) and the homeowner's own page. No step was assigned to change them.
- **What changed.** A new short step, T383, swaps those words for the brand setting, so every text and the page read exactly as today under "Ask Hava" and follow a new name automatically. T295 now waits for it. The Spanish texts stay Spanish, and no text is added or removed.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## A fee check that tripped on two old tests (plan change, D-2832, November 11)

- **What happened.** The step that makes sure a no-fee job can only unlock the job it was recorded for was built, but two older tests failed against it: they unlocked jobs without the stored fee record every real pick has. The step was not allowed to touch those tests.
- **What changed.** The step may now add the missing fee records to those two tests, and only that: every check in them stays exactly as it was. It is now a harness step (the kind allowed to adjust earlier tests), and the Stripe charge-ID step that edits the same test file waits for it.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## A step that says the plan is wrong now waits for the plan fix (harness change, D-2859, November 11)

- **What happened.** Twice today a step (the no-fee check and the brand switch) stopped on its first try and said plainly that the plan had to change first. The runner treated that like an ordinary failed try and ran the same step again, unchanged, one or two more times; each repeat hit the same wall and spent a lot of usage for nothing.
- **What changed.** A step that finds it cannot pass without a change the plan forbids it to make now says so in a fixed first line, naming the file and the step that owns it (a hard job or its own failing test does not count). Once the reviewer agrees, the runner stops it at once, lists it under "Needs attention" on the status page and leaves a note in the outbox. It comes back after the plan is fixed, with the tries it has left; if the report turns out to be wrong, one command brings it straight back.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## The no-fee check meets a third old test (plan change, D-2896, November 11)

- **What happened.** The no-fee check step tried again after this morning's fix and found one more older test it was not allowed to touch. That test lets two businesses quote the same job, then assumes the homeowner's first pick went to a particular one of them; really the page lists them in an order that comes out either way, so with the new check the test failed about half the time.
- **What changed.** The step may now fix that test's setup so it uses the business the pick really went to, and only that: every check in it stays exactly as it was. The step that adds job details to the same test file now waits for it, so only one step edits the file at a time. No other test calls the no-fee check with a guessed business, so a fourth surprise of this kind is not expected.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Showing an edited or withdrawn quote gets its own step (plan change, D-2912, November 11)

- **What happened.** The step that lets a business edit or withdraw its quote before a pick stopped on its first try: showing the homeowner "Updated" or "Withdrawn by the business" needs the quote list, the LIST text and an older test, none of which that step was allowed to touch, and it was already at its size limit.
- **What changed.** The business side (edit, withdraw, the notes check and quote formats) stays in that step. A new small step, T384, right after it, shows the change to the homeowner: an edited quote says "Updated" with the time, and a withdrawn one stays in its place with "Withdrawn by the business", so no other quote's number changes, and it can never be picked. The same step fixes a small mix-up found on the way: after a business couldn't take a pick, the LIST text could number quotes differently from the page, so "2 YES" might have picked a different business than line 2; now the LIST uses the page's numbers. One older test only gains the two new fields; every check in it stays exactly as it was. The later step that keeps quote numbers fixed once shown now waits for it.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Jobs that would fail quietly now raise an alert (T327, D-2849 to D-2851, November 11)

- **What changed.** A build check now fails whenever the app can queue a background job that nothing runs, unless the job is on a short list naming the task that will build it. And once an hour, in the test and live projects, the system raises one high alert per kind of background job that failed because nothing runs it.
- **Two gaps to know about.** The alert names the kind of job, but the count of failed jobs is only in the log, because alerts have no place for extra detail yet. And the "auto-confirm did not go through" notice to a business (D-2785) has no task assigned to build it; it is on the list under the task that created it until the plan names one.
- **Three more notes from the review (D-2852, D-2853).** The count is still only in the log, not on the alert. The task listed as owner of that auto-confirm notice (T209) is already finished, so it will not build it; the plan needs a real owner. And once you resolve one of these alerts, the next hourly check raises it again if the stuck jobs are still there, so clear or fix the jobs before resolving it. Two checks at once now raise one alert, not two.

## Business names come from what the business types at sign-up (plan change, D-2943, November 11)

- **What happened.** The step that gives each business's name to the LIST text and the "who's calling" text stopped on its first try. The plan said to read the name from the business's license record, but the app never keeps names from the state contractor list, and nothing ties a business to its line on the city license list, so there was no name to read.
- **What changed.** Sign-up now asks for the business name and, if it has one, the trade name (DBA), and keeps them on the business's own record, as the original blueprint's business record already did. Each name is checked for phone numbers, links and "find us on" wording; a bad one is shown back with the reason. Texts and quote cards use the trade name if given, otherwise the business name. The owner's personal name from the city list is never kept.
- **Calls Claude made that you may want to check.** This replaces the November 9 note that the name would come from the license record. For a business with no state license, the names it types are the ones checked against the city license list; no match means it waits as pending, as today. For a licensed business, the name is not yet checked against its state record, because the app doesn't read that record at sign-up yet. The same missing read is also what the identity code needs (the phone or email on the state record), so a follow-up plan change will add it before business sign-up is switched on; until then a licensed business could type another business's name. A business that matched the city list only on the owner's personal name will show as pending on later daily checks, because that name isn't kept. Businesses still can't change the name themselves after sign-up.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## Sign-up reads the business's own license record (plan change, D-2954, November 11)

- **What happened.** The November 11 change about business names left one hole: for a business with a state contractor license, nothing checked the name it typed against its state record, and nothing gave the identity code the phone or email on that record, because the app keeps no names or contact details from the daily license lists.
- **What changed.** A new step (T385) looks up only the signing-up business's own license record when sign-up needs it, and keeps nothing from it. The license number is fixed once, when the license is checked, so a later screen can't swap in someone else's number. The name the business typed is compared with the record's business name and trade name (DBA); if neither matches, the sign-up waits for your review instead of going live. The identity code goes to the phone, then the email, then the mailing address on that record. For a business with no state license, the contact comes from its line on the city license list. The served sign-up (T302) now waits for this step.
- **Expect more sign-ups in your review queue.** The state contractor site's public record seems to show a business name, phone, city and ZIP, but no email, often no street address and no trade name. So: a business whose record phone can't get texts may have no other way to get a code and will wait for you; a business that typed only its trade name, or wrote "LLC" where the record doesn't, will wait for you; and a city-list line without a single clear license number gives no contact and will wait for you. Each of these is a safe default (review, never a wrong activation).
- **Calls Claude made that you may want to check.** The record's qualifying party or owner name is never read or compared. A record phone that isn't marked as a landline gets a text first. If the state record can't be read, the business is asked to try again and you get one alert a day, with no details in it.
- **Still open.** When a business says "That number is old" and fixes its record, nothing yet checks the daily lists for the new contact and restarts its sign-up; that needs an owner in a later plan change.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## A late payment on a pick the system ended is refunded from the first check (plan change, D-2970, November 11)

- **What happened.** The step that refunds a payment arriving after the system had already ended a pick stopped on its first try. Its plan changes the 30-minute payment check so that the check itself queues the refund and alerts you, but an older test expected the refund to be queued later, when the pick side reported the payment, so that test could not pass.
- **What changed.** That one line of the older test now expects "already queued" at the later report. The test still checks that you get exactly one alert and exactly one refund job; only which step queues it first moved. Nothing else in that test changes, beyond the refund label change planned on November 9.
- **Also fixed.** The November 9 note gave this step's database change number 0176; a later change already moved it to 0177, and the plan now says so.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## T164: quote formats, notes, and changing or withdrawing a quote (D-2897 to D-2901)

- **What changed.** The quote form now shows only the price boxes for the job type's one format, with the same plain definition the homeowner sees. A price per visit must say how often (weekly, every two weeks, monthly, every 3 months or once a year), or the business picks "Other: enter the monthly amount". A note to the homeowner is limited to 300 characters and comes back with the reason if it holds a phone number, link, email, or a line like "text me", "Venmo" or "cash discount". Before any pick a business can change or withdraw its quote from the job page; after a pick it can't. A changed quote keeps its place in line.
- **Still to come.** The homeowner seeing "Updated" or "Withdrawn by the business" is the next step (T384). The AI check on notes is ready to plug in but has no AI behind it yet.

## The build now works four tasks at once (plan change, D-2986, November 11)

- **What changed.** You asked to speed the build up. Since this morning the token pacer almost never held a task back; the number of lanes did. The runner now works up to four tasks side by side instead of three.
- **What stays the same.** Two tasks side by side still never touch the same files or sit in different stages. If one extra lane fails twice in a row for a harness reason, the runner drops to one lane by itself and tells you why.
- **Cost.** About 62M tokens are left this week before Thursday's 17:00 UTC reset; four lanes will use them sooner, as you said is fine. With more branches open at once, tasks will more often need `main` merged in before they land.
- **Undo.** Setting the lane count back to 3 is a one-line logged change.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## A late payment on a pick the system ended is kept on record and refunded (plan change, D-3007, November 11)

- **What happened.** The step that refunds a payment arriving after the system had already ended a pick stopped a second time. Its plan has the system keep a record of that payment and queue its refund, but an older test expected the system to keep no record of it at all, so no build could pass both.
- **What changed.** That older test still checks that an ended pick is never handed to the business. Instead of "nothing is kept", it now checks that the payment and its record are kept, and that exactly one refund job and one alert to you are made. A stale comment in another test is corrected too. Every other test that touches these payments was checked; none other needs a change.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## The pick email gets its "Can't take it" link (plan change, D-3024, November 11)

- **What happened.** The step that adds the "Can't take it" link to the email a business gets when it is picked stopped on its first try. Its plan pointed it at the wrong file, and the email's words are shared texts it wasn't allowed to change. Adding the link to those texts also breaks five older tests that build the same email or every text with a fixed list of sample values.
- **What changed.** The work is split in two. The first step now puts the link's address in where the email is built. A new follow-up step (T386) adds the line to both pick emails (regular and emergency) in English, "Can't take it:" and the link, and in Spanish, "¿No puede aceptarlo?" and the link. The five older tests only gain a sample address; every check they make stays the same. The link opens a page that asks the business to sign in, and it carries no homeowner details. The full journey test of the business side waits for the new step.
- **Calls Claude made that you may want to check.** In the email the address shows as plain text, not a button; making it clickable is a small later change.

## A partial or foreign-currency refund is checked on every path, and the business is not told "refunded" (plan change, D-3018, November 11)

- **What happened.** The step that checks how much Stripe actually refunded stopped: two of the places it has to reach belonged to earlier, finished steps. A refund confirmed by Stripe's later notification skipped the check, and the "your introduction fee is refunded" message to the business is sent by another part of the system that didn't know about the check.
- **What changed.** The same step may now change exactly those two places. A refund confirmed later is checked the same way as one confirmed at once. If Stripe refunded less than the full fee, or in a currency other than US dollars, the job still closes as before, you get the alert, and the business does not get the "refunded" message; you decide what to tell them. If Stripe simply didn't say the amount or the currency, the message goes as today, because the system only ever asks for full refunds. If the system can't reach Stripe to check before sending the message, it closes nothing yet and tries again on its next run, so an unchecked refund is never announced. No other step and no test written by another step changes.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## T384: the homeowner sees a changed or withdrawn quote (D-2987 to D-2990)

- **What changed.** When a business changes its quote before any pick, the homeowner's quote page and the quote card show "Updated Nov 3, 9:15 a.m. Arizona time", and the quote keeps its number. A withdrawn quote keeps its number and place, says "Withdrawn by the business" and has no Pick button; no one can pick it by page, by "2 YES" text or as a backup. The LIST text now numbers each line with the quote's page number, so "2 YES" always picks the quote shown as 2 (before, after a failed pick the list could renumber and "2 YES" could pick a different business).
- **One thing you may want changed.** The LIST text ends "for example 2 YES" whatever quote 2 is, even when quote 2 was withdrawn. It is a fixed line from an earlier step; changing it to name a quote she can pick would be a small later task.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## The "job confirmed" email's sign-in link now works (T269, D-3025 to D-3028, November 11)

- **What it does.** The link in that email opens business sign-in for the person it was sent to. Pressing "Sign in" emails them the usual one-time sign-in link; after that link (and the new-device code, when asked) they land on that job's page. The link alone never signs anyone in or shows any job detail. A changed, expired or someone else's link just shows the normal sign-in form.
- **One wording point for later.** The screen with the button reuses today's words, "Press the button to finish signing in.", although pressing it sends an email. A small copy change would fit better; this task was not allowed to write new wording.
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## T214: the share box at the pick and "Can't take it" (D-2992 to D-2994)

- **What changed.** Before her final Pick the homeowner sees an unticked box: "Share my first name and the job address with the business for quote #2 once they accept." Pressing Pick without ticking it shows the page again with the error by the box; nothing is picked and no code is sent. The tick is logged with the pick. The pick notice now carries a "Can't take it" link for the business; pressing it ends the pick at once with no fee and moves the pick to her backup, or reopens her quotes.
- **One thing you may want changed.** The box names "the business for quote #2" until businesses' names are stored for the page; the Spanish label is "Compartir mi nombre de pila y la dirección del trabajo con ... cuando acepte."
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## T165: business names, license numbers and Google and Yelp links at sign-up (D-3033 to D-3036)

- **What changed.** The sign-up form now asks the business name (needed), a trade name or DBA, the ROC, BTR and city license numbers it has, and an optional Google Business Profile link and Yelp link. A name with a phone number, a link or "find us on Google" is sent back with the reason and nothing is saved. A link is kept only if it is on Google's or Yelp's own site and the page opens. Saved links show on every quote card as two plain links, "Google" and "Yelp", with no stars or counts.
- **One thing you may want changed.** Links are checked when they are saved, not again later; a page Google or Yelp takes down stays on the cards until the business changes it in the portal (a later task).
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## T228: leaving Ask Hava and the optional reason (D-3044 to D-3048)

- **What changed.** A business owner can leave Ask Hava from the portal (the page is built; it goes live with the portal's routes). The page lists what leaving does before the one button: open quotes are withdrawn ("Withdrawn by the business."), a pick waiting for its Confirm ends with no fee and goes to the homeowner's backup, saved payment cards are removed, the team is signed out, and the charge and account records stay 7 years. It asks once, optionally, why, with "Busy for a while" first and a pointer to "Busy for a number of days"; a business paused more than 2 weeks is asked the same question once. The answer changes nothing about its jobs or fees.
- **One thing you may want changed.** Until the sign-in checks for it, a member of a business that left could ask for a new sign-in link; nothing they could do there sends them jobs (D-3045).
- **After review (D-3048).** Leaving now withdraws every quote the business has, including on jobs past Confirm, so none can come back if a charge fails. The 2-week pause question is asked only when the business paused itself, never when you or a rule paused it. The screens no longer say notices stop, since only job cards stop today. Still open: removing a card at Stripe is tried once, with no retry yet, and a business that left can still ask for a sign-in link (both wait on later tasks).
- **Nothing needs you now.**

## T316: one read of each business's public name (D-2923)

- **What changed.** The app can now look up the name to show for a business: its trade name (DBA) if it gave one at sign-up, otherwise its business name, checked again for phone numbers, links and "find us on" wording. The LIST reply and the "who's calling" text will use it once their own steps are built (T317, T318).
- **Worth a look.** A business whose stored name fails that check, or that has no name stored, is left out of the list and you get one digest alert naming only the business, not the name. A business can't edit its name in the portal yet.
- **Nothing needs you now.**

## T317: a limit on new requests by text, and LIST names each business (D-3084 to D-3087)

- **What changed.** A phone can open at most 5 new requests by text in an hour (and all phones together have an hourly cap); a 6th is not answered and you get one alert with no phone or words in it. Replies inside an open request, HELP, STOP and START after a STOP are never limited. A LIST reply now names each business that quoted.
- **One thing you may want changed.** A text that matches the 911 list (for example "I smell gas") is never limited, so the homeowner always gets the 911 safety text, even at her limit. The cost: someone sending many such texts from many phones would get past the hourly cap. If you want a separate cap on emergency texts, say so; it needs a spec change.
- **Nothing needs you now.**

## Pre-flight fixes, round 4 (D-3106)

- **What changed.** A read-only check of the queued tasks against the code found plans a worker could not have finished as written; the plans were corrected before any of them started. One queued task (T365, the phone read-back fix) was dropped because an earlier task already built and tested that fix. Three small tasks were added: T401 lets the security probe check the released job's page in the business portal, and T402 and T403 let emergency-job texts (including the who's-calling and missed-call texts) and quick replies go out at night as the quiet-hours rules allow, once the new text sender is in.
- **Worth knowing.** Until T402 and T403 land, a text about an emergency job or a reply to a homeowner's text that is queued between 8 p.m. and 8 a.m. waits until 8 a.m. The 911 safety text, STOP/HELP replies and pick codes are not affected: they go at any hour as before.
- **Nothing needs you now.**

## Runner: lanes now prefer different parts of the app (D-3082)

- **What changed.** When several tasks are equally urgent, the runner now starts first one that works in a part of the app no other lane is working in. Two lanes in the same part both edit its notes file, and the second then needs an extra session to merge; that happened 6 times today (3 in portals, 2 in payments, 1 in quotes).
- **What did not change.** Resyncs, your "claim first" list and the longest-chain order still come first, and every lane still fills: if every waiting task overlaps, the runner claims as before.
- **To turn it off.** Set `prefer_disjoint_crates` to `false` in `kit/runner.json`.
- **Nothing needs you now.**

## Runner: a free lane is filled after every run, not only after a claim (D-3140)

- **What happened.** Late on November 11 lane 4 sat empty for about 15 minutes with 20 tasks ready: the runs that noticed it were not hand-offs, and only a hand-off started a run for a free lane. For most of the rest of that hour lanes 1, 3 and 5 had no worker but each still held a finished task waiting for its merge, which by design keeps the lane busy; one merged task waited 26 minutes for the runner to notice, behind the start-of-run smoke test.
- **What changed.** Every run that ends now starts a run for each free lane with a task ready, except a run that itself found nothing to claim, so it cannot loop. Nothing starts while main is red or the usage pacer waits, and never more lanes than are in use.
- **Still open.** Noticing a merged task sooner (before the smoke test) would save about 25 minutes per merge; that is a separate runner change for later.

## Ci: the slow Rust steps now run side by side (D-3142)

- **What changed.** The longest part of `Ci`, the "Checks" job, ran everything one after another. Its lint step (fmt and clippy), the database query check and the slowest tests (the compile-fail tests and the prompt-injection property tests) now run in a second job, "Lint and slow tests", at the same time. Measured on today's 12 task runs, `Ci` took about 17 minutes (median 1022 s); it should take about 12 (about 710 s).
- **What did not change.** Every test, lint and check still runs on every task head, with the same commands, and `Ci` is green only when all of them pass. The check names you see (Ci, Twin, Ally, Governance) are the same.
- **Worth knowing.** The measurement found that none of the build caches were being reused: what the nightly saves is pushed out of GitHub's 10 GB cache within hours, so every run builds from scratch. That is a separate fix, to be measured first. The new job uses about 6 more runner-minutes per run; the repository is public, so this costs nothing.
- **Nothing needs you now.**

## Texts now actually go out, once, and never at night by mistake (T356, D-3145 to D-3149)

- **What changed.** A new worker job sends the texts the app queues for homeowners. Just before each one goes it checks the 8 a.m. to 8 p.m. window again, the texting switch and the opt-out list. A text queued at night waits for 8 a.m. If Twilio's answer is lost (a timeout or a crash mid-send), the text is never sent a second time: it is marked "unknown", an important one goes to her by email, and you get one low-priority alert. A text queued while the homeowner line was off or suspended is dropped, not sent late, and an opt-out confirmation older than 5 minutes is never sent.
- **Worth knowing.** Texts to businesses are not sent by this job yet; they wait in the outbox for a later task.
- **Needs you at the account checkpoint.** A new setting, `ASKHAVA_HOMEOWNER_NUMBER`, names the homeowner texting number. The test and live projects refuse to start without it, because with no number nothing is texted and every opt-out confirmation text would quietly expire (D-3149).
- **A gap still open: texts to businesses have no sender (D-3149).** Job-card and pick notices to a business are queued as texts and counted as texted, so no email goes in their place, but nothing sends them yet. The plan needs a task that sends business texts from the business line; until then a business that would have been texted a notice gets neither the text nor the email for it. Nothing needs you now; the next plan change should add that task.
- **Other fixes from review.** One unreadable text can no longer jam the queue (it is dropped and logged), a failing text never stops the minute-by-minute sender, and a text's email copy is in the person's own language.

## T248: markets as data, ZIP locations, and each business's travel radius (D-3113 to D-3116)

- **What changed.** The towns Ask Hava covers now live in one reviewed file, `docs/catalog/markets.yaml`, with one market today: Lake Havasu City (ZIPs 86403, 86404 and 86406 from the Census, plus 86405, the PO-box ZIP). No market has a launch date; recording one is your later action. Each ZIP's location is the Census point for that ZIP, never a street address. Sign-up now asks a business for its base ZIP and how many miles it will travel (1 to 100), and sign-up can't finish without them. Matching by distance comes later (T249).
- **Draft wording to approve.** "How many miles will you travel for a job?" Spanish draft: "¿Hasta cuántas millas viaja para un trabajo?" Hint: "Any whole number from 1 to 100, like 25. We count straight-line miles, not road miles, so the drive may be longer." The copy panel and cold read suggested a shorter label ("Miles you'll travel for a job" or "Most miles you'll drive to a job"), since the page heading already asks "How far do you travel for jobs?"; the question is kept word for word as the task gave it until you choose.
- **Worth a look.** 86404 also covers Crystal Beach and Desert Hills; it counts as Lake Havasu City. 86515 (Window Rock) is left out of the location table because the Census puts its point in New Mexico, so a job there has no location yet.
- **Nothing needs you now.**

## T268: the sign-up consent box and the welcome email (D-3184 to D-3188)

- **What changed.** The business sign-up form now has the agreement box for notices, never ticked. A sign-up without the tick is not sent and the box says why. When a business is activated, by its code or by your approval, one welcome email is queued.
- **Worth a look.** The welcome and "texts to your phone are off" emails cannot go out yet. Nothing in the app can send through Resend or look up a business's email address yet. Until a later task adds that, these emails keep retrying and an activated business gets no job cards (D-3186).
- **Two follow-up tasks are needed (D-3186, D-3187).** One must build the email sender and send again any welcome that never went out. The other must store the owner and the agreement in the same step as the sign-up, or stop activation when no agreement is stored.
- **Draft wording to approve.** Box heading: "Getting job requests and notices". Error: "Tick the box to agree to get notices. We send job requests by email, so we can't sign you up without it." Second error, when texts were chosen but no phone was given: "Add the phone number for job texts, or choose email only." Welcome subject: "Ask Hava: Welcome, you're signed up for job requests". Stop subject: "Ask Hava: Texts to your phone ending 0142 are off" (the last 4 digits change for each phone).

## T412 and T415: business sign-in addresses and phones are kept, sealed, in the vault (D-3262)

- **What changed.** Business sign-in could not be finished: nothing in the app keeps a business person's email address or texting phone in a form it can look up, so there was nowhere to send the sign-in link or the new-device code. A new task, T412, keeps each person's sign-in address and texting phone encrypted in the vault and finds the right people when someone types their address. Only the server can read a value, for sign-in, account emails and the phone approval page, and every read is logged. A second task, T415, connects it: a phone a business links is stored there too, and a daily sweep deletes what is no longer needed.
- **How long an old address is kept.** 30 days after a person is removed, changes their address or the business leaves, and as long as an email to it is still waiting to go. That covers the "your address was changed" notice and the bounce checks, which look 14 days apart. A phone number is deleted the day after it is unlinked.
- **For the business data page and the data list.** This is a new place where business contact details are kept: each team member's sign-in email and texting phone, encrypted, kept 30 days after last use. The business data page and the data inventory should list it (PRIV-016); the privacy policy's business records line is still blank (`docs/legal/privacy-policy.md:95`).
- **What waits on it.** The business sign-in pages (T280), the phone approval page (T397), the served business sign-up (T302) and the step-up pages for address changes (T364) now wait for these tasks. T412 also waits for two earlier vault tasks (T266, T273), which must change the same file first. Fourteen queued database changes were renumbered by one so they still run in order; none had started.

## Pre-flight fixes, round 10 (D-3263)

- **What changed.** Five queued tasks would have failed an existing check or could not be built from what came before them. The phone-approval database change is split into two files, so 14 queued database changes move up one number (none had started). Calls and texts from a team member's phone that is waiting for your approval are still refused. The two new legal drafts (the Spanish business terms summary and the Twilio campaign description) now also add themselves to the legal-document check. The safe-mode release hold checks again every 15 minutes in a way the task system supports.
- **One new task.** T414 lets the end-to-end tests read the emails the fake email service received. The journey test with texts turned off (web and email only) now runs inside T222 and checks that no text is sent; its checks of the emails themselves wait (see below).
- **Worth a look: no task sends email yet.** No task in the plan yet wires the app to send its emails through Resend (job-card, quote, safety and account emails, D-3186). A future task must build that sender; until then those emails are not sent and the tests that read them wait.

## T362: one test waits for the quote page to finish loading (D-3270)

- **What changed.** Once the quote page's live-update script is served, one keyboard test pressed Tab before the page finished loading; T362 may now add a single "wait for the page to load" line to that test, with every check in it unchanged.

## Pre-flight fixes, round 11 (D-3286)

- **What changed.** Five queued tasks got small wording fixes so they can run as written: two no longer load a large document they only add one line to, one uses the existing Spanish "we continue in English" text instead of adding a second copy, one has a corrected line reference, and two have their size estimates refreshed; no product rule changed.

## Performance: measure first, targets as goals (D-3292)

- **What was decided (by Fable, under your standing rule).** The speed targets in the performance review you shared are adopted as goals, not hard rules yet: the ZIP lookup should answer in under a tenth of a second and the matching step in under a quarter of a second for 95 of 100 requests, errors under 1 in 1,000, and the phone-page scores (LCP, INP, CLS) within Google's "good" range in a lab test. Faster figures (1.5 seconds to show a page, for example) are reported but not required.
- **Nothing blocks the build on speed before launch.** Each check run reports the speed of the main pages and warns if one gets more than 25% slower; it never fails a change for time. Before launch, at the war games and at Gate C, the goals are checked once on measured numbers and then become real requirements.
- **Three new tasks, measurement only.** T416 adds counters for database work (how many queries a page makes, how long a request waits for a database connection), T417 builds a benchmark on fake data the size of the Phoenix metro and writes the first report, and T418 adds the phone-page lab test and the warning in each check run. They run beside the current work. No fix is made until the numbers show it is needed, and no speed fix may weaken privacy, sign-in checks, duplicate-charge protection or payments.
- **Worth a look.** The three tasks are in the current stage, so the stage cannot finish until they are done; they depend on nothing still in progress, so this should cost no time unless one of them gets stuck.

## Crate notes condensed for room (D-3304)

- Four module notes (messaging, payments, picks, portals) were shortened from 120 to about 90 lines by joining related lines, with nothing removed, so later tasks have room to add to them.
- Three more module notes (businesses, intake, quotes) were shortened the same way to about 90 lines each, with nothing removed (D-3308).

## Fewer tokens per task: output rules and a per-role count (D-3305)

- **What changed (your instruction, November 12).** Every task prompt now has a short "Output discipline" section: workers never read a long file whole, send test and build output to a log and show only the failures and the summary, look at a summary of a change before the whole change, and write one report at the end. The reviewer and the fix-round workers get the same rules. Each prompt grew by about 265 tokens.
- **What is now measured.** For each task the build records the worker's tokens and number of turns separately from the reviewer's, and the same split for each attempt, so the next look at token use can see whether the long sessions are shrinking.
- **Worth a look.** The token counts the build records count each reply once per piece of the reply, so in the transcripts checked here they read about 1.8 times higher than the real use (the CI sessions have not been checked); this change keeps them as they are, so they stay comparable with earlier tasks, and the turn counts are exact. Correcting the totals is a separate decision, because the pacer's limits were learned from the higher numbers.

## A privacy test that failed by chance gets a fix, first in line (plan change, D-3324, November 12)

- **What happened.** A test that checks no stored row holds a blocked caller's number, its last 4 digits or the PIN searched whole rows as text, so a random code in a row sometimes contained the same 4 digits by chance (about 1 run in 250) and failed a pull request that changed only documents. A new step, T419, makes the test look only where text is stored and adds a case for the chance match; no check is loosened and no app code changes. It is the next step the build picks up. Nothing needs you.

## Three held tasks under their size limits (D-3325)

- T340, T271 and T126 now find their line in the big architecture notes by search instead of loading that whole section, so the build can run them; nothing they must do changed.

## Phone-page speed test and the speed report in each check run (T418, D-3342, D-3343)

- Each check run now times the quote page in a test phone browser (slowed like a mid-range phone on a weak mobile signal) and adds a speed table to the run's summary. It only warns, it never fails a run. The other pages it should time (home, ZIP result, the first request step, Confirm, the business home) are not served yet, so they show "not measured" until they are.
- One follow-up for a later task: the rule that decides when the TypeScript checks run should also cover the new speed test folder, but that rule has a locked copy in the hand-in script, so a task that owns that script should change both together.

## Re-sending an emergency job's details once the address arrives (T255 plan fix, D-3358)

- The task that shares an emergency job's details after the homeowner sends her address late was stuck: the code that proves "this pick was paid" could not be reached from its file. It now gets one narrow, internal way to re-confirm a pick, which only reads that pick's own recorded, successful, not refunded and not disputed payment. It is used only after the system confirms the job was waiting for the address after an earlier, verified release. Nothing else can use it, and a first release still needs Stripe's signed confirmation.

## The new name, Laftly (plan change, D-3347, November 12)

- **What changed (your instruction).** The product is now **Laftly**, the company **Laftly LLC**, the website **laftly.com**, and emails come from **jobs@notify.laftly.com**; Spanish uses "Laftly" too. The rules, the spec and the build instructions now say Laftly. Internal names that no customer sees (code, database and server names, the repository) stay as they are, because renaming them only adds risk.
- **How the switch happens.** Ten new steps go first in line. T420 to T427 make the tests read the name from the one brand file instead of spelling "Ask Hava"; T428 then switches that file to Laftly and re-issues the legal drafts and the card-authorization wording (a new version) under the new name; T429 renames the copy and voice guides. Until T428 merges, the app still says "Ask Hava".
- **Your hands-on steps (Claude never does these).** (1) Point laftly.com's DNS where the build tells you (T116). (2) Add the sending domain notify.laftly.com in Resend. (3) Register the Twilio brand and texting campaign (10DLC) under Laftly LLC, set the Verify service's name to "Laftly", and set the opt-out replies to the Laftly wording. (4) Set the Stripe account's business name to Laftly and its statement descriptor prefix to LAFTLY. (5) Set up the Google Business profile as Laftly. (6) Run a USPTO trademark search for "Laftly" before spending on the brand. (7) The Stage 0.5 go is now for the laftly.com page.
- **Worth a look.** The spec still answers "Is Laftly part of a local business with Hava in its name?", which was written for a local business named Hava. If that no longer matters, say so and it comes out.

## The new look, built from your guide (D-3331, November 12)

- **What changed.** Your light, photo-first homepage guide is now the design every page, portal screen and email follows ("V6", in `docs/design/DESIGN_SPEC.md`), replacing the dark plaster and brass look. Warm ivory, evergreen buttons, a real photo on the first phone screen and one box to describe the job, as in your guide.
- **What we improved.** All text is at least 16 px (the guide went down to 10 to 13 px). The focus outline is darker so keyboard users can see it everywhere. "Near Havasu?" is gone: the site never guesses where someone is. The arrow on the button and the example buttons that needed scripts are gone. All words were rewritten in the Ask Hava voice, with the required lines (free for you, not a contractor, the 911 note) in place.
- **Laftly.** The design, the sample pages and the pictures now say Laftly, with your connected-form mark redrawn so it stays sharp. The app's own name setting and the fixed legal lines still say Ask Hava until the rename step changes them in one go.
- **Design pass.** The photo sits in an arch on desktop and fills more of the first phone screen. The steps, the quote cards, the fee table, the quote page and the footer were all redrawn.
- **Before launch.** The kitchen photo is a concept image from your guide. It must be replaced with licensed photos before the site goes live.
- **Pictures to look at:** `docs/design/mockups/` (phone home page, phone full page, desktop home page, desktop full page, phone quote page).
- **After an independent review.** The ZIP box on the home page was taken out: it asked for the ZIP before the texting consent and the 18+ line, so the chat asks for it instead, as before. The business fee card now also explains visit-fee quotes ($25) and repeating jobs like weekly pool cleaning (4 months of the price, never more than $75), and says "pay only when you confirm a pick". The "Who runs" block has places for the mailing address and help email.
- **Build steps updated.** The three website build steps, the spec lines and the build notes that still described plaster and brass now describe this look; the old textures and fonts are deleted. The textures step now serves the photo and the mark. Nothing needs you now.

## A check for leftover merge-conflict lines (D-3307)

- On November 12 a commit that still had merge-conflict lines in this file passed every check and was found by hand; a new check now fails the build and the worker's local gate on any such line in any tracked file.

## Back to one task per code area at a time (D-3386)

- On November 12 we let two tasks work in the same code area at once to keep more lanes busy, with a rule to undo it if more than 1 merge in 5 needed redoing. 3 of the next 10 did, all over the same notes file, so it is back to one. Nothing needs you now.

## A wrong "lease freed" report after a stopped session (D-3419)

- On November 11 a stopped session's clean-up step said it had freed its task when it had not, so a follow-up run started for nothing. The step now reports those cases correctly. A second idea, stopping old check runs when a newer change arrives, is on hold because an existing test forbids it; nothing needs you now.

## Runner: a lane whose worker's machine died is freed at the next runner cycle, not after 3 hours (D-3417, November 13)

- **What happened.** Twice in the last 48 hours a worker's GitHub machine was lost mid-task, so its safety hand-in never ran and the lane sat idle until its 3-hour lease ran out (T215: about 2 hours, T249: about 2 hours 45 minutes; about 7 idle lane-hours in all).
- **What changed.** Each cycle now asks GitHub whether a lane's worker run is still alive. When that run has been finished for at least 10 minutes without handing in, the next runner cycle frees the lane exactly as an expired lease frees it (cycles start on merges, on other lanes' runs and on the hourly schedule, so typically within about an hour instead of the 3-hour expiry): the task goes back to the queue with no attempt used, and a change it already finished and had reviewed is picked up as before. Any doubt (GitHub unreadable, a re-run in progress) keeps the lane held as before. Nothing cancels a run.
- **Decided for you (by Fable under your standing rule).** Yes, with those conditions. A lane where the safety hand-in ran but still did not free it (T327's case) is freed by the same rule too; finding out why that happened is a separate follow-up.
- **Nothing needs you now.**

## Pull requests now wait their turn to catch up with main (D-3418)

- When one task merged, the runner used to bring every other waiting task up to date at once, which restarted all their checks; only one could merge next, so about 2 check runs per merge were thrown away. Now only the oldest waiting task is brought up to date, and the next one gets its turn when it merges or drops out. Nothing needs you now.

## One more prep step before the Laftly switch (T428 plan fix, D-3430)

- The step that switches the name to Laftly stopped before changing anything: six existing tests still spelled "Ask Hava", the old version line of the texting terms, or the first version of the card-authorization wording, and that step is not allowed to edit them. A new step, T431, runs just before it and makes those six tests read the name, the version line and the wording version from where the app keeps them. Every test still checks exactly what it checked before; nothing is loosened. Nothing needs you now.

## Where an emergency job's address is kept (T255 plan fix 2, D-3431)

- The task that sends an emergency job's details once the homeowner texts her address late was stuck again: her name and address were saved as a separate record that the release, the call read-back and the 180-day deletion never look at. Now they are saved on her own record, the one that already holds her phone, so the business gets her name and address once, only after the confirmed, paid pick, never her phone, and the deletion clears them on time. An answer for a request the deletion may already have cleared is not saved.
- A new task, T432, connects the live path: today nothing in the running app asks her for her name and address or passes her answer on, so the question and her answer are wired in after T255.

## T255 gets back an attempt lost to an outage (D-3442, November 13)

- T255's last attempt ended after 26 minutes because the AI service refused the worker's login (a 403 error at its front door), not because of anything in the task. Fable, deciding for you overnight, gave the attempt back once. If the retry fails for any reason, T255 waits for you. A later change will make this kind of outage not use up an attempt automatically. Nothing needs you now.

## An AI-service outage no longer uses up a task's attempts (D-3443, November 13)

- This morning three tasks each lost an attempt because the AI service refused the worker's login, not because of anything in the work. Now, when a worker's session is cut off by an error from the AI service itself (a refused login, an overloaded or failing service) before it handed anything in or pushed anything, the task simply goes back in the queue with its attempts untouched. A task gets this at most twice in a row; a third such cut-off counts as usual, so nothing can loop forever.
- If three sessions are cut off this way within an hour, you get an outbox note: that usually means the build's AI login needs a look or the service is down. Nothing needs you now.

## Cheaper fix rounds, tighter output, two tasks per area again (D-3444, November 13)

- You asked for anything that saves tokens and build time without hurting quality. Three changes. First, when the reviewer finds problems, the helper that fixes them now starts from the reviewer's list, the first helper's summary and a list of the changed files, and opens only the files the problems point to, instead of rereading the whole task from scratch; it runs the full checks once at the end. Second, every helper keeps each command's printed output shorter (half the old limit) and reads files in smaller pieces, never the same part twice. Third, two tasks may again work in the same area of the app at once: the clashes that made us drop to one all came from a one-off tidy-up of three of those notes files while work was running there, so tidy-ups now wait until no task is working in that area. The reviewer and every check still run on every task, and if more than 1 merge in 5 needs a redo over the next 10, it goes back to one per area. Nothing needs you now.

## Three big build tasks split in two (D-3445, November 13)

- You asked for anything that saves tokens and build time without hurting quality. Three tasks we have not started yet were each split into two smaller ones: the money view and intake report, the approved-phone gate, and the security-event cap with the daily cleanups (the AI-call budgets task stays whole: its halves could not be built apart). The first half builds the module and its data, the second wires it into pages or routes. Every requirement and test stays, each half has its own tests and its own Opus review, and the halves can overlap with other work. Long tasks cost the most because each step rereads a growing context; the four biggest past tasks used 42% of the build's tokens.
- The terms task and the texting-campaign task also get a note that the brand is Laftly, so old "Ask Hava" wording in their notes is not copied. Nothing needs you now.

## Shorter critical path, legacy dependency edges dropped (D-3446, November 13)

- You asked whether we can work faster without problems. The build's speed is now set by the longest chain of tasks that must run one after another, not by how many helpers we have. We traced that chain and removed a handful of ordering links that were left over from an earlier plan or were simply wrong, keeping every link where one task truly needs another's code or data, and every point where the build waits for you, including the war-games go. The longest chain of tasks that must run one after another went from 51 to 49, which lets more work happen side by side. Every task keeps its tests and its Opus review, and the automatic checks confirm the plan is still correctly ordered. Nothing needs you now.

## Two planning slips fixed (D-3467, November 13)

- The task that adds the "Can't take it" line to the pick notice stopped because an older test keeps a fixed list of the blanks the text templates may have, and the new blank was not on it. That task may now add the one new blank to the list; the test still catches any other unexpected blank, so it is not loosened. The call-status task, which edits the same test file, now waits for it.
- Eleven tasks were held because an earlier planning note wrote a file path in a shortened form the plan checker could not find. The note cannot be edited (the decision log is append-only), so those tasks now point at this fix instead; each task's own instructions already carry everything that note said for it. Nothing needs you now.

## Two oversized tasks made smaller (D-3468, November 13)

- Two queued tasks were too big for one working session, mostly because each one loaded a very long part of the architecture notes it only needed to add one line to. Both now add that line the way other tasks do (look it up, don't load the whole section), which brings them well under the limit.
- The payments task was also split in two: one small task makes sure that when a pick ends, the homeowner is offered the next quote; the other makes sure the payment checks, refunds and the nightly reconcile actually run. Each half has its own tests and its own Opus review, and the money review still covers both.
- The consent-records cleanup task was kept as one task, because its single test covers the whole cleanup and neither half could be tested on its own.

## A withdrawn pick now tells its business; the opt-out "still open" email; the safety call's task (T330, D-3462 to D-3466, November 13)

- When a homeowner picks a different quote, or texts CANCEL while a pick waits, the first business's owner and "Confirm and billing" people now get one notice: "Laftly: The homeowner withdrew their pick for job 1042, so there's nothing to accept. You weren't charged." (Spanish draft too.) These words are new and have not been through the copy panel yet; please read them.
- A homeowner who opts out while a request is still open now gets, by email only and only if we have her email, "Your request 1042 is still open. Close it on your quote page." Nothing is texted.
- The safety voice call's task now has a home in the worker. The switch is off, as it must be until you record the attorney's approval (T407 builds that), so no call is ever placed today. A new optional setting, `ASKHAVA_MAIN_NUMBER`, will hold the Laftly main number the call reads as its callback; none is set.
- The pick notice text now ends with a "Can't take it" link (Spanish draft: "¿No puede aceptarlo?"). Reviewers suggested "Can't take it? <link>" or "Can't take it (no fee): <link>" to answer the fee worry; the words were kept as planned (D-3453). Tell us if you want the change.

## One shared email per homeowner, for now (D-3459, November 13)

- When a homeowner picks on the quote page and chooses to be reached by email, the address is stored once on her record, not once per job. If she later shares a different address on a new job, the new one replaces the old one everywhere: a business she picked on the earlier job would then see the new address, and emails about the earlier job would go there too. Both addresses are hers and only businesses she picked see them, but the earlier business sees one she did not share with it. We accepted this for now; keeping a separate address per pick is a follow-up. Nothing needs you now unless you want that follow-up done before launch.

## Token counts fixed; fix rounds must be re-reviewed (D-3475, November 13)

Two runner fixes are queued first. The runner was counting tokens about 1.65 times over, because each reply appears on several lines of a session log; T438 counts each reply once and corrects the pacer's estimates for the older numbers. Your weekly usage reading comes from the plan itself, so it was never wrong. T439 makes the runner refuse a hand-in unless an Opus reviewer approved the exact final commit and every new commit was made by a worker, not the coordinating session; three of four fix rounds checked earlier this week had merged without that second look. Nothing needs you.

## The unreachable-homeowner steps now run (D-3486 to D-3490, November 13)

- After a business is given a homeowner's details, the worker now sends the "no call yet" reminders at 24 and 48 hours, returns a job whose business never called at 72 hours, asks an email-contact homeowner at 72 hours whether the business emailed her, and decides the automatic refund at 96 hours, retrying an hour later while the refund is still waiting on Stripe. The missed-call text waits for 8 a.m. unless the job is an emergency, and a number that can't be texted gets it by email.
- For now these homeowner messages from the steps go in English: the step cannot read the language of her request yet (D-3489). Spanish conversations are off at launch, so nothing changes today; a follow-up should pass her language along before Spanish is switched on. Done in T590 (D-5540): the missed-call text, its email copy and the who's-calling text now follow her request's language.

## Smaller crate guides: less to read for every AI session, fewer merge collisions (D-3474, November 13)

- **Why.** Each part of the app (a crate) has a guide file that the AI tool loads by itself whenever a session opens a file in that part. Those guides had grown to as much as 72 KB, about a third of every working session's reading, and two tasks writing the same part often collided on the same long line.
- **What changed.** Each guide now holds only what the part is for and the things a change must never break, each with its test, at most 8 KB. Everything else moved word for word, by a script that checked nothing was lost, into a notes file next to it with one short note per line, which sessions search by requirement number instead of reading whole. Two tasks that both add notes now merge without a collision. Total guide size went from about 591 KB to 79 KB.
- **Still to come.** One small tooling task (T437, the next one the runner picks up) lets every task write the new notes files and makes the runner count the guide's size. Until it lands, tasks add their notes at the end of the guide. Nothing needs you now.
## A cheap pre-check for plan gaps (D-3496, November 13)

- Since November 10, nineteen build attempts stopped because a task's change broke a file another task owns. Each one wasted a whole session. The plan check now also warns, before a task starts, when its goal changes something a file it may not touch uses, quotes a value a test it may not edit pins, or claims such a test "passes unchanged". It only warns; it holds nothing. Tried on the past cases, it would have flagged 4 of 15. Most of the rest were hidden behavior no text check can see. Nothing needs you.

## A nightly check that failed by chance (D-3499, November 13)

- Last night's full check failed because one planted bug in the license filter was caught only by a randomized test, which misses it about once in 100 runs. A failed nightly stops the runner from starting new work, so the build sat idle for hours. A small tooling task (T442, the next one the runner picks up) points that check, and two others found the same way, at fixed tests that catch the bug every time. Nothing is removed or weakened. Nothing needs you.
## Two more queued tasks split; splitting alone does not save tokens (D-3497, November 13)

Two large queued tasks were each split in two: the homeowner choosing a package on a tiered quote (T341, now with T440 for the pages) and a quote keeping its number once shown (T361, now with T441 for the pages). Each half has its own tests and review, nothing in the product changes, and no requirement or test was dropped. Measuring last week's finished tasks showed that splitting does not by itself cut the total tokens, because every task carries the same start-up, rules and review cost; it makes each attempt shorter, a failed attempt cheaper, and lets the halves run beside other work. So two other candidates were left whole. Nothing needs you.

- **T438 plan gap (D-3536):** the usage-count fix hit a test it was not allowed to touch; the fallback usage ledger is now left as it is (it only matters when no fresh reading exists), so the test passes unchanged; T438 is re-queued for one more try.
## Workers spend fewer tokens waiting and re-reading (D-3530, November 13)

- Most of a worker's cost is re-reading its own growing conversation on every step. Workers now skip the opening full test run when their starting point is a version the runner has just shown to be healthy, run the full test suite once before handing in instead of about three times, check a small fix with that part's own tests, wait about ten minutes between checks on a running test instead of about three, and do their foreseeable look-ups in one step. Task instructions now quote only what each past decision chose, with a pointer to the full entry; the largest instructions shrink by about a sixth. A new tooling task (T443) has the runner itself rerun the full suite after a fix round, at no AI cost. The reviewer, the pre-hand-in checks and the GitHub checks are unchanged. Expected saving: roughly 15 to 25% of worker tokens, to be measured on the next 20 finished tasks. Nothing needs you.

## Business sign-in unblocked; plan merges wait for a quiet moment; four small fixes (D-3562, D-3563, November 13)

- **T280 plan gap (D-3562):** the task that serves the business sign-in pages had no way to find, from a team member, which business, sign-in address and own texting phone that person has, and it could not add one. It now also adds one small lookup in the businesses part that returns only record IDs; the address and number stay locked in the vault, and a code still never goes to another person's phone. T280 is re-queued for one more try.
- **When a plan change may merge (D-3563, the overseer's rule of November 13, 1:50 pm MST):** while a finished task waits to merge, a plan change merges only if its own checks are green on the latest code, it touches nothing that task or any task being worked owns or is described by, and it changes no check or rule that task's work could fail. Otherwise it waits, because every merge restarts the waiting task's checks; plan changes are batched.
- **A missing test (T444):** a new small task adds the test that makes sure a job's ZIP is read only from a property in the job's own town.
- **Privacy scanner room (D-3563):** the decision log is 3.2 MB and the privacy scanner refused files over 4 MB; the limit is now 12 MB, so the log stays fully scanned for a long while. Nothing is scanned less than before.
- **Brand in two legal tasks:** T111 and T113 already tell the worker the name is Laftly; nothing changed.
- **Runner hiccup fix (T445):** a chance failure in last night's full check kept the runner from starting new work for about 2 hours. A small tooling task makes the first failed run on older code stop blocking once newer code is on main (a second failure in a row, or any failure on the latest code, still stops everything), and lets a plan change move a waiting task to another stage.
- **T328 plan gap (D-3579):** when a pick ends because the payment did not go through, the homeowner should get the "couldn't take it this time, here are your other quotes" text. The pick records hold no phone number, so the text now goes through the same path the other job texts use, which already looks up her number safely, respects her opt-out and quiet hours (at once only for an emergency job), and sends it once per pick in English or Spanish. One gap is logged: the spec says she should get it by email when she can't be texted (for example after STOP); that email is a new small task (T446) because it needs new email wording. T328 is re-queued for one more try.
- **T341 plan gap (D-3580):** when someone texts "2 YES" for a quote that has packages, the text can't say which package, so nothing is picked and she gets a short new reply with her quote page link to choose there. That reply is new wording in English and Spanish; it goes through the usual wording checks. T341 is re-queued for one more try.
- **Package quotes at the pick (T341, D-3574):** a homeowner who picks a package on the quote page is charged the introduction fee by job size for that package's price, and the package is saved with her pick; if the business changed its packages since she looked (a name or a price), nothing is picked and the page can show the packages again, so she is never charged on a price she didn't see (D-3575). A per-visit price is priced on how often visits happen ($160 a visit, weekly, gives the $75 fee). Texting "2 YES" for a package quote picks nothing and sends her the quote page link: "Laftly: Quote 2 on request 1042 has a few packages to choose from. Nothing's picked yet. Pick the one you want on your quote page: <link>" (Spanish too). Whether a text should be able to name a package is still your call.

## Three small fixes from a spot check of earlier repair rounds (D-3581, November 13)

- A spot check of repairs made before November 13 found four gaps, all confirmed in the code. Three small tasks fix them:
  - **T447:** if a database blip happens while a text is being sent, the text is now retried instead of dropped, so an "unsubscribed" confirmation can't be lost.
  - **T448:** the privacy mask in the homeowner's data download now hides phone numbers written with slashes, underscores, tabs or long dashes too.
  - **T449:** emergency texts now count toward the "too many requests" alarm (they are still never refused), and one security test now checks that a link made for one team member can never act as another.
- **T280:** the business sign-in pages are now served, and every new device needs the one-time code. They cannot email a sign-in link yet: no email provider (Resend) client is set up in the app, so until the task that sets it up, no business can sign in on a live server (nothing is sent, and the page says "Check your email" as always). In dev and CI, without Twilio settings, the code step never succeeds, on purpose.

## Business sign-up gets its code screens (D-3602, November 14)

- The task that puts business sign-up online (T302) found that two screens were never planned: the one where the business types the code we send to the number on its license record, and the one where it types the code we email. The form also had no way to choose job texts or give a phone number for them. A new small task (T450) adds those screens and the choice (email stays the default; texts are only offered once business texting is on, with a phone box and the full consent wording before any code is sent). T302 then runs after it.

## Three queued tasks fixed before they start; a runner slip closed (D-3618, D-3619, November 14)

- A look ahead at the next tasks found three that could not finish as written. The phone-approval task (T396) now changes a function without breaking another task's test; the package-choice pages (T440) need to carry the chosen package through the two confirmation steps, but T440 had already started, so that fix waits until its worker reports it or the next plan change; and the business portal task (T300) can't yet fill the "Your numbers" panel or list a saved card, because nothing reads those numbers yet.
- **What you'll see:** until a new small task (T451) adds those readers, the portal's "Your numbers" panel shows only fees, and the billing page shows no saved card. Nothing is wrong with the money; the numbers just aren't wired in yet.
- **Runner slip:** one runner started the sign-up task (T302) using an old copy of the plan, before its new prerequisite (T450) was done. T302 gets one more try once T450 is in, and a queued runner fix (T445) makes the runner always use the latest plan before starting work.

## Business sign-up steps open without a sign-in, and only those (D-3641, November 14)

- The sign-up task (T302) hit one more snag: the security tests that check every page's door treated only the first sign-up page as open to the public, so the later steps (code entry, email check, service area) would have been wrongly locked behind a business sign-in. T302 now updates those tests with an exact list of the sign-up step pages; everything else under the business area, including the post-sign-up capability step, stays locked, and a test proves an unknown sign-up path is still refused. T302 now waits for two other tasks that touch the same test files.
## The design file sheds its build history (D-3620, November 14)

- `docs/architecture.md` had grown to almost half a megabyte, and most of it (about 290 KB) was a diary: one "what this task built" paragraph per finished task. Every worker told to read one of those sections carried all of it on every turn, and every task adding its paragraph to the same spot caused merge clashes. Those 182 paragraphs (including two from tasks that finished during this change) now live, word for word, in the notes file of the part of the app each one is about (`app/<part>/NOTES.md`), one short line each, findable by task number; 24 that belong to no single part, or can't sit under `app/`, are in `docs/build-notes.md`. A script proved nothing was lost or doubled.
- From now on a task writes its "what I built" line in that notes file, never in the design file. A check lists any that slip back in; for now it only warns, because tasks started before this change still write them the old way, and those get swept into the notes files. Once those tasks are finished, a later change makes the check fail the build. The design file keeps only the design (now about 200 KB).
- Effect on the waiting tasks: the typical task's starting load drops from about 20% to 14% of the working memory, the largest from 62% to 46%, and only 4 tasks are above 40% (8 before). A few tasks already in progress (T280, T449) wrote a diary paragraph the old way. Both will need one automatic re-sync; the paragraphs themselves are swept into the notes files afterwards by a single command (T341's and T433's, which finished first, already were).
- The business sign-in task (T280) used its last try on a merge-up session that stopped without handing in; part of the trouble was that it still had to write its notes into the big architecture file the evening's change cleared out. Its instructions now keep those notes out of that file, which gives it one more try (D-3652).

## Paid charges now show in the books; two old tests updated to match (D-3658, November 14)

- The task that records each successful charge in the money ledger (T359) found two older tests that still expected no ledger entry after a charge. Both were really checking that nothing is charged twice; they now expect exactly one charge entry for the pick and still catch any second one. Free picks are untouched and still expect no charge. T359 gets one more try.

## Business account emails are written; Spanish job-type names are missing (D-3682 to D-3685, November 14)

- The emails a business gets after an account change (a changed notice or backup address, a bouncing address, a phone a team member linked, the sample job card and pick, the emergency test, after-hours emergencies turned off or paused, and job types changed by a license update) now have their English and Spanish words and a sender. They still wait to go out until business email addresses can be read by the sender.
- When a team member's email bounces, only the owner is told (at the owner's own working addresses), since the email names the bouncing address.
- The "Approve" link in the phone-linked email works for 7 days.
- The catalog has no Spanish job-type names, so the Spanish license-change email names job types in English. Adding Spanish names to the catalog would fix it.

## The notes-file switch split in two so it can land (D-3698, November 14)

- The small tooling task that lets every task write the new crate notes files (T437) ran out of tries. Its work was fine, but its last step tidied every crate guide while every other task was still adding lines to those same guides, so it collided with nearly every merge: 7 merge-ups and a failed merge. Those guide collisions were about a quarter of all the AI time spent in the last day.
- T437 now does only the tooling part and touches no guide; once it lands, tasks write their notes into the notes files, which merge without collisions. A new tiny task (T465) does the tidy-up right after. Nothing needs you.

## Sign-up and business portal pages get a shared form stylesheet (D-3699, D-3700, November 14)

- Two tasks stopped on the same accessibility check: the business sign-up form (T302) and the business portal home and notice settings (T300). The tick boxes and round choice buttons had no edge strong enough to pass, because the site has no styling yet, and on the sign-up form a hint sat on the same line as its label. These were planning gaps, not mistakes by the workers.
- A new small task (T466) serves one tiny shared stylesheet for forms, beside the one the feedback page already has: dark-edged boxes and buttons, and each hint on its own line. The sign-up form, the portal pages, the capability step (T464), the Confirm page (T261), the job types page (T375) and the Spanish sign-up form (T202) link it. No accessibility check was loosened; the site's full look later (T101) can absorb it.
- The email action-link pages (T301) have the same kind of boxes, but that task was running when this change was made (it has since stopped on a different planning gap), so it was not changed here. Its own fix can add the same one line.

## The email action-link pages can be tested as the rules say (D-3706, November 14)

- The task that turns on the links in business emails (T301) stopped a second time on a planning gap: the shared security test expected a business's Quote link to open its quote form even when no job card had gone out, and expected another business's link on that job to open too. The rules say a Quote link opens only from that business's own job card.
- The test's sample job now has its card sent, as a real one would, and the other business's link must get the plain "not found" answer and change nothing. That is a stricter check, not a looser one.
- The same task also links the shared form stylesheet on the action pages, as planned when the sign-up and portal pages got it. It now waits for that stylesheet task (T466) and the sign-up task (T302). Nothing needs you.
- One risk worth a look: the sign-up task (T302) has already used 5 tries, and this task now waits for it. Both change the same shared security test file, so one has to go first; T302 going first changes the least. If T302 stops again, its own fix can put this task first instead.

## The name-and-address answer and the 911 check (D-3705, November 14)

- The spec says the 911 word check never runs on a homeowner's answer to "What's your first name and street address?", so a street like "Smoke Tree" never sets it off. Taken literally, a text like "smoke coming out of the outlet in 2 rooms" sent while that question is open would be filed as her name and street and get no 911 text. The check is now skipped only when the text looks like an answer: a name, a house number and a street, with no 911 words around them. Anything else gets the normal check.
- What this costs: an answer with a street name like "Smoke Tree Ave" and no house number gets the 911 text it did not need; when she replies SAFE she is asked for her name and address again. A very short text like "garage 2 fires" sent while the question is open would still skip the check. If you'd rather lean either way, say so. (Changed December 18 by D-7400: short texts like that now get the normal check; see "Emergency words that look like an address" below.)

## A pick ended by a fee-mode switch gets its own recorded reason (D-3722, November 14)

- The task that serves the business's Confirm page (T261) stopped on a planning gap. When you switch between size tiers and a flat fee while a pick waits, that pick can't be confirmed and ends with no fee (D-1871). The plan said it ends through the "Can't take it" path with its own reason, but nothing builds that reason, and the Confirm page task may not change the picks code or the database.
- A new small task (T467) adds the reason, "fee terms changed", and the one call that ends a pick with it. It reuses the "Can't take it" steps, so the pick moves to her backup or she gets her "couldn't take it" text with her other quotes, and it never counts against the business. "Can't take it" now sends her that text too; before, nothing did.
- It does nothing if the fee mode didn't really change, or if a charge for that pick is already going through (for example while the bank checks it): that charge finishes at the fee fixed at the pick. When it does end the pick, it also closes the pick's payment in the same step, so a press arriving a moment later can't start a charge. The Confirm page also stops opening a payment once the terms changed.
- Three older gaps found on the way are written down for a later planning change: no text yet tells her "your backup has your pick now", no task serves the "Can't take it" page itself, and when the confirm window simply runs out the pick doesn't move to her backup or text her.
- The Confirm page task now waits for T467 and was given a little more room. Fourteen queued tasks had their database change numbers moved up by one so they stay in order; nothing they do changed. No fee, amount or check changed. Nothing needs you.

## Stage-5 tasks fixed before they start (D-3744, November 14)

- Scouts read the next stage's tasks against the code before any worker picks them up, and found about twenty places where a worker would have stopped on a planning gap (each stop costs about 5 million tokens). These were fixed by editing the existing tasks only: their wording, the files they own, what they wait for and how big they may be. No task was added, no check was loosened and no fee or amount changed.
- Examples: the journey tests now wait for the pieces they actually use (J3 waits for the safe-mode release, J4 for the homeowner portal and J3, J2 for the email Confirm, Hold, Away and Busy links); the owner sign-in for browser tests is shared in one helper so it runs once; the Approve-phone link uses the real time the email was sent; Stripe's written answer is filed where the code already reads it; the photo and mark task can now edit the pages they go on.
- Left for a later planning change, written down in D-3744: a few tasks are at the size limit and should be split; the Spanish versions of the email-check page and the capability step of business sign-up; the code switch that keeps Spanish conversations off until the texting campaign note is filed; the "Can't take it" page route; the "your backup has your pick" text; and the task that actually sends email through Resend. Nothing needs you.
## Sign-up's email code and first sign-in link get the code paths they need (D-3743, November 14)

- A check ahead of the sign-up task that serves the email code and activation (T461) found it could not send either email it must send: the email code that proves the business owns its address, and the normal sign-in link sent when the account turns on. The code that makes and stores a sign-in link is closed off inside another part of the app, and nothing emails an address-check code at all.
- A new small task (T468) opens those paths: one call that sends an owner's sign-in link, one that finds the sign-up's address ID, and an email for the 6-digit code that never stores the code itself. T461 now waits for it and uses them. T461 had no room in its size limit for this work, so it went into a new task.
- Code emails are capped: at most 5 a day for one sign-up and 10 an hour from one internet address, the same caps the homeowner code sends use. A press past the cap sends nothing, so nobody can flood an inbox or use up the email service's daily allowance.
- The ask to give the later sign-up journey task (T464) more room was not done: build tasks are capped at 600 lines. If it runs out of room, a later planning change splits its browser test into its own task.
- Same gap as before (D-3186): the app has no email sending service hooked up yet, so in the running app neither the code nor the link reaches a real inbox. No real business can finish sign-up until that is built. The tests use a fake mail service, and nothing needs you now.

## Email sending, the "backup has your pick" text and the "Can't take it" page get their tasks (D-3750, November 14)

- The app still sends no email at all: nothing connects it to the email service, so sign-in links, sign-up codes, welcome emails, job cards and receipts are stored and never go out. Two new tasks fix that. T469 sets up the email service connection from settings and hands it to every part that sends account email; T470 adds the background job that sends every stored email, never sending one twice, and drops (unsent) any notice to a business that has left or a team member who was removed, since those emails carry a personal sign-in link. During the build they only ever talk to the fake email service; the real key is read only after your Gate C go.
- Every email counts against one daily allowance, 100 a day on the free plan (a setting), with the less urgent emails held back above 90% as the spec says. The sign-up code caps from last time are unchanged.
- T471 sends her the "your backup has your pick now" text, which nothing sent before, on every path that moves a pick to her backup, and makes the confirm window running out move the pick to her backup or send her "couldn't take it" text, like the other paths. A business leaving now sends her that text too.
- On an emergency job that text goes at once, any hour, as the rules allow for her pick texts; otherwise it waits for 8 a.m. to 8 p.m. The same task also fixes an emergency pick that runs out its 60 minutes: until now the job went back to her quotes but the pick just sat there, with no move to her backup and no text.
- T472 serves the "Can't take it" page that the Confirm page and the pick email already link to. T473 pins one test-server image by its exact fingerprint, which the supply-chain security test (T121) needs; T121 also tightens two sign-in forms to refuse unknown fields.
- Still open, written down in D-3750: the alerts to your phone at 70% of the daily and 80% of the monthly email allowance aren't built yet, and they are needed before launch, since 100 emails a day can run out. No fee, amount or check changed. Nothing needs you now.

## A finished task wrongly failed when main turned red (D-3752, November 14)

- A nightly test run failed after the notes-file task (T437) merged, so the runner blamed it as the latest merge. The fix-main step found the real cause elsewhere (an earlier texting change, being fixed separately) and undid nothing. Even so, when main turned green again the runner counted a failed attempt against T437 and blocked it, which held up the rest of this stage.
- T437 gets one more attempt that only re-checks its work, already on main, and records that check. A new runner task (T474) makes the runner count a failure only when the fix-main step actually undid that task's files. No fee, wording or check changed. Nothing needs you.

## Health page, scorecard and report readers, the five-year purge, the Spanish switch and three splits (D-3753, November 14)

- Several owner pages (the health page, the pilot scorecard, the monthly intake report) were planned as pages that would read other parts of the app directly, which the app's own rules forbid. New tasks T475, T477 and T478 add the small read-only functions those pages need, each inside the part that owns the data; T476 now builds the health page and T479 the "Not a fit for us" button and its records. The health page's "uptime" is the app's time since its last start plus the worker's state; a 30-day uptime figure is UptimeRobot's own, linked rather than copied.
- The five-year deletion of consent and opt-out records (T321) will not loosen the rule that the app can never change or delete those records. Instead the database gets one narrow delete function per table that removes a number's records only when the database itself sees that the last text to or from that number is more than 5 years old, and only records that are themselves that old; it never removes the opt-out record that keeps a number blocked. One app rule (each part of the database names only its own tables) gets one written-down exception so the consent check can read when the number was last texted. All the existing tests that guard those records stay exactly as they are. This is privacy work, so it gets two review rounds.
- "Spanish conversations" now gets a stored switch (T480). It cannot be turned on until you have recorded the paid professional translation review of every Spanish text (date, reviewer and which versions), the campaign note's date and reference and the Spanish sample message; until then it stays off, as it is today.
- The restore replay (T110) gets two helper functions first (T481): one marks a text as sent when the carrier's log shows it went, one rebuilds a lost charge record from Stripe's own record without charging anyone again.
- Three oversized tasks were split: HELP's automatic answers (T482, from T151), the "away until" date on the business home and the Google and Yelp links (T483, from T204), and the safety-call button, the owner-recorded opt-out and Stripe's written answer (T484, from T108). One later AI task's database step was renumbered (T236). No fee, wording rule or check changed, no test was weakened, and nothing needs you now.

## The business sign-up form now saves (D-3723, D-3724, D-3725, D-3726, November 14)

- Sending the business sign-up form now saves the business, its email, its agreement, its names and its licenses, ties the browser to that sign-up with a secure cookie, checks its license record and shows where its code will go. A business whose record has no usable contact is saved and waits for your review.
- Not built yet: when the public license record can't be read, the business gets a plain "try again" error with no words of ours, because no page text exists for it yet; a pest business that doesn't tick the license box is saved without a pest license, so it gets no pest jobs; and the form has no box for a septic pumper's ADEQ septage-hauler license, so a septic business is saved without one and gets no septic jobs until that box is added (its BTR number is never taken as that license, D-3726). A form that is sent back now leaves no saved email behind (D-3725). No fee, wording or check changed. Nothing needs you.

## Two missing readers for sign-up and the free first win (D-3779, November 14)

- The sign-up steps (T460) need to check how far a sign-up has got before each step, and nothing in the app let them read that. A small new task (T485) adds that read. It shows only the step reached, whether the code was passed and whether the email was checked, never any contact details.
- The Confirm page (T261) has to decide whether a business gets its free first win, which depends on when it joined and when its trade opened. The app never read the join date and never recorded when a trade was switched on. A new task (T486) adds both. From now on, the first time a trade is switched on is recorded.
- How the plan reads the rule: only the trades picked on the sign-up form count. The 90 days run from the latest time a trade was switched on, so a trade that closes and reopens after launch gets a fresh 90 days. Only you can switch trades, and a business gets one free win at most, so switching back and forth gives nothing extra. A business that joined in time keeps its free win even if its trade is switched off later. Trades already on today count as open from before launch, so the launch window covers them.
- Sixteen later tasks' database change files were renumbered by one to keep the order. No fee, wording or check changed, and nothing needs you now.

## The business portal is served (T300, D-3664, November 14)

- Signed-in businesses can now open their account home, billing with the statement download, notice settings and a released job's page. Anyone not signed in as a business gets a short page with a link to sign in; anything that isn't theirs gets the same "Page not found" page.
- Two things are still missing because no part of the app reads them yet: the released job's page shows "Job 0" and no call list, and "Your numbers" shows only the fee total (as already planned for T451). A small follow-up is needed for the job number and call list. Nothing needs you.

## A business's quote link: the fee shown, and a double tap (D-3672, D-3673, November 14)

- The quote form a business opens from its email now shows the introduction fee by job size for its price whenever the form comes back to it (a missing fact, a note that was turned back, or the "bigger than your largest job" check). A quote with nothing wrong is still sent on the first press without the fee shown first, because the page has no price until it is sent; showing the fee as the price is typed needs a small browser extra that no task has built yet.
- If a business presses "Send quote" twice quickly, the quote is sent once, but the second press shows a plain "not found" page instead of the quote they just sent, so they may think it failed. Fixing it needs a small change in the portal module that this task could not make; it is reported for the plan. No fee, wording or check changed. Nothing needs you.

## Five big queued tasks split in two (D-3805, November 15)

- As you asked, five queued stage-5 tasks that looked likely to run well past 80 builder turns are now two smaller tasks each, with the same requirements and tests and nothing dropped: the ops alerts and safe mode (T105, T487), the Spanish site pages and the Spanish business sign-up (T202, T488), the web chat's conversation and its pages (T103, T489), the email provider and the mailers it feeds (T469, T490), and the "backup has your pick" text and the Confirm window's end (T471, T491).
- Shorter sessions cost far fewer tokens per turn, so this should cut cost without changing what gets built. Several other big tasks were left whole where a split would not have a clean seam; the decision entry says why for each. Nothing needs you.
- A test-only fix (D-3811): three runner tests read the lane number of the GitHub job they ran in, so every task handed in on lanes 2 to 7 failed its final check through no fault of its own (T461 lost one attempt, about 18.5M tokens). The tests now ignore the job's lane and check exactly what they did before. Nothing needs you.

## The Confirm and pay page: unblocked by a small test-setup task and a split (D-3813, November 15)

- The task that serves the Confirm and pay page (T261) was stuck: the end-to-end test server had no fake Stripe settings, so the page could not be served in the browser tests, and the work was about twice its size limit. A new small task (T492) gives the test server fake Stripe settings, a test publishable key and a launch date, and T261 is now four smaller tasks (T493, T494, T261, T495) with the same requirements and tests, plus the fixes its reviewer asked for. The test and live servers refuse to start without the launch date and the Stripe page key, so nobody is charged or let off a fee by a missing date; on a developer's machine without them the page says "Card payments can't be taken right now." and charges nothing. Nothing needs you; the real launch date and keys are set only at Gate C.

## The runner no longer starts empty backup runs for a task the plan dropped (D-3812, November 15)

- A task removed from the plan (T365) was still waiting in the runner's state, so each backup run gave it a lane, refused it at claim time, sat idle and started another: about 33 empty runs in under 5 hours. The runner now skips, when deciding how many runs to start, any task the plan check has already turned away and still turns away, so this loop stops; tasks the check has not yet judged still get their runs. Nothing needs you.
- A test-only fix (D-3829): one database test sometimes ran its "as the owner" step on a connection still set to the app's restricted role, so it failed at random (T493 lost an attempt). It now resets the role first. Nothing needs you.

## A flagged business sign-up now says it is waiting for review (D-3830, November 15)

- A business whose sign-up is flagged for your review used to be shown "We'll tell you once, by email, when requests in your trade start.", which is wrong for them. The sign-up task (T461) now also owns that screen and shows one plain line instead: the sign-up is waiting for review and its status will come by email. It promises no decision time. Nothing needs you.

## The Confirm and pay page's accessibility check moves into its own task (D-3836, November 15)

- The Confirm and pay page task (T261) was built but failed the accessibility check, because the check needs every page listed with a test state and that listing had been planned for a later task. T261 now adds it itself; the later task keeps only the browser journey test. Nothing needs you.

## Pages are checked for accessibility before a task hands in (D-3837, November 15)

- The required accessibility check used to run only after a task handed in, so one missing page listing cost the Confirm and pay task a whole attempt. Each task that changes a page now runs that check on its own branch first and fixes what it finds; one that changes no page skips it. The plan check also now warns when a task will add a page without its accessibility listing: it names 4 queued tasks (the legal pages, help pages, accessibility statement and health check) for a later plan fix. Nothing needs you.

## Accessibility checks: three plan fixes (D-3838, November 15)

- The Confirm and pay page's accessibility state now uses a page that shows no card form, because the card form loads Stripe's own code, which the checker can't scan cleanly; a new small task (T496) will fake Stripe's code in the checker and add the card-form check later. Stripe's own card box itself showed two accessibility problems (a hidden field that can take focus, and low contrast inside it); those are inside Stripe's part, which we don't control, so they are covered by the hands-on VoiceOver check rather than the automatic one, and T496 passing does not mean Stripe's box is clean.
- The sign-up inbox-check task (T462) may now give the answer buttons a minimum size, so they pass the small-screen tap-target check.
- Five other page tasks now add their pages to the accessibility checker in the same change, so the check does not fail when they land. Nothing needs you.

## Plan fixes before the stage-5 tasks start (D-3844, November 15)

- Before any of the 92 waiting stage-5 tasks starts, five checkers read each one against the code. Twenty-two of the 23 problems they reported were real and are fixed in the plan; one was a false alarm and nothing was changed for it.
- One new small task (T497) lets the fake Twilio, Stripe and AI services be told to fail, so the "vendor outage" journey (J4) can be tested. The AI part of that journey is fully tested only later, once the app actually talks to the AI (T299, phase 2).
- The help auto-answer about cost keeps the fixed wording "$25, $75 or $199", as the requirement says, and a test now fails if the fee amounts in the code ever change without that text changing.
- The 8.6% sales-tax set-aside is now a real setting (default 8.6%) that you can change later.
- Nothing needs you.
## A business that shares its email inbox cannot confirm a pick yet (D-3717, November 15)

- When a business's sign-in email is a shared inbox, pressing "Confirm and pay" first needs a fresh code sent to the owner. The Confirm page (T261) refuses that press and charges nothing, but no task in the plan yet builds the route that sends the code, so such a business cannot confirm any pick. This needs a follow-up task in the plan before launch; nothing else needs you. Update (D-5313): T810 builds that step.

## Repeat customers are free at Confirm, and bank approvals stay on one payment (D-3719, November 15)

- Money: a homeowner's pick of a business she was already introduced to is now recorded as free at Confirm, as the fee rules say; the first build charged it the full introduction fee by job size. When a card's bank asks the business to approve a payment, the page now uses the same payment even after a weekend, so a business is never asked to approve a second one. Nothing needs you.
- Money, one gap left: the app's list of a homeowner's earlier jobs holds only the first job of each request. A second job she opened in the same request (by answering "also" with another job) is left out, and its record is removed when the request closes. So if a business was picked and paid on such a second job, a later pick of the same business by the same homeowner is charged the full fee instead of $0, and may use up that business's free first win. This needs a follow-up task: the intake part must list those second jobs too and keep them after a request closes. Until then, the repeat-customer rule is tested only inside the payments code, not through the served Confirm page.

## A homeowner's CANCEL can still miss a charge already under way (D-3717, November 15)

- Money, one gap left: when a business presses "Confirm and pay", the app checks that the pick still waits and the homeowner has not paused it, then sends the charge to Stripe. If the homeowner texts CANCEL in the few seconds between that check and Stripe's answer, the charge can still go through on a pick she withdrew, and no contact is released.
- Why not fixed here: the fix belongs in the picks code (CANCEL should end the pending payment the same way "can't take this job" already does), which this task does not own. A follow-up task for the picks code is needed; it is logged in D-3717 for the planner to add.

## Making the documents short and well organized before phase 2 (D-3856, November 15)

- As you asked, 17 new tasks run at the end of phase 1, before the account checkpoint. One measures every document a future AI session or you will need and plans the changes; the rest carry the plan out.
- A new one-page-per-area summary of the decisions still in force (`docs/decisions-current.md`) lets a session find the rules without reading the full 3.5 MB decision log. The log itself stays whole as the record.
- The crate notes, test design, architecture notes, operating manual, your owner guide and the reference guides get shorter and better organized. A checker proves nothing was lost: every removed line must point to the lines that now hold its content, and lines other documents point to stay as they are.
- Old hand-off notes and answered review items move, unchanged, to an archive with an index.
- Size limits and checks keep the documents from growing wordy again; the same pass repeats at the end of phase 2.
- Nothing needs you.

## The business journey test can now check what happens after payment (D-3862, November 15)

- The full business-journey test (T099) stopped because the test's fake Stripe and the app used different signing keys, so the test could not send the app a valid "payment succeeded" message. A small new task (T515) gives the tests the app's per-run test key, so they can sign that message as Stripe would. The fake Stripe's messages also gain one field every real Stripe message has (whether it is live or a test), so the app acts on them. The app's own checks stay as strict as before.
- Nothing needs you.

## A second look at the business-journey test (D-3863, November 15)

- Following your new rule, Fable looked at the business-journey test after its first failure. The plan for that test now says how the free first win is tested (the sample business is dated inside the first 90 days) and where each check reads its result.
- Fable also found two problems in the helper task the test waits for: the fake Stripe leaves out one field the app checks, and the sample data has no homeowner. That task had already started, so the fix is written up separately and is used only if the task does not fix them itself.
- Nothing needs you.

## The stage-4 tidy-up is planned properly before it runs (D-3870, November 15)

- As you asked, Fable checked the stage-4 tidy-up task before it ran. It found that the tool for spotting copied code did not exist yet, and that the job was too big for one task. A small new task builds that tool, and the clean-up of copied code is split in two. The tidy-up task now also says exactly how it proves the architecture notes are current.
- Nothing needs you.

## Fable checks every task before it runs, for the rest of phase 1 (D-3871, November 15)

- As you asked, Fable now looks over each phase-1 task before it starts, a group at a time, and any fix goes into the plan before the task runs. This replaces the earlier pre-start checks.
- The first check, of the copied-code tool and the first copied-code clean-up, made two small fixes: one group is marked as the other clean-up's, and both clean-ups now refresh the plan's fingerprint when they change the tool's keep-list.
- A third fix, making the tool's tests use their own sample files so the later clean-ups can change its keep-list freely, came too late: the tool's task had already started. If its tests turn out to depend on the real keep-list, a small follow-up task fixes them before the clean-ups run. Lesson: plan fixes must land before a task can start.
- Nothing needs you.

## Fable's first group of pre-start checks for stage 5 (D-3877, November 15)

- Fable checked the first stage-5 tasks before they start, and the plan now fixes what would have made them fail. Among them: the site's restyle may adjust the one old test that expects the plain header, and the quote page's close button may adjust the one security-test line that sends it an extra field. Both now run on Opus with a security review.
- Nothing in the app raised the alerts for "Stripe errors over 30 minutes" or "the health check failed twice". A new small task now raises both; UptimeRobot's own check still emails you directly as before.
- Nothing needs you.

## Fable's second group of pre-start checks for stage 5 (D-3878, November 16)

- Fable checked the next six stage-5 tasks before they start, and the plan now fixes what would have made them fail. The main one: the copy checker would have failed the exact sentences the spec requires (the launch-offer line, the 911 note, the AI wording, the Spanish lines). A small new task teaches it to skip Spanish text and any sentence marked with the requirement that fixes its words; a marked sentence the requirement doesn't hold still fails, so the marker can't hide ordinary copy.
- The homeowner and business data pages have no draft document, so their words are written into the pages from the spec. The number of days business records are kept is still the blank you fill in before publishing, as in the privacy policy draft.
- The site's page addresses are now fixed: /how-it-works, /es/how-it-works, /services, /help and /request for starting a request.
- The portal form styles and the emails still used the old colours; a second small task moves them to the new look's colours and makes the email footer text 16 px.
- Nothing needs you.

## A new business cannot yet save its card on the Confirm page (D-3857, November 16)

- The business-journey test (T099) found that no page in the app records a business's agreement to be charged for picks. The Confirm page shows the "save my card" box but ignores it, and the app refuses every Confirm, free or paid, until that agreement is on file. So a brand-new business cannot confirm its first pick through the app today.
- The tests record the agreement directly in the database so the rest of the journey can be checked. The fix belongs to the Confirm page's owner: make the box save the agreement. Claude logged it for that task.
- Nothing needs you.
## Fable's third group of pre-start checks for stage 5 (D-3879, November 16)
- The services page must say "Get quotes from licensed plumbers." with each trade's plural name, but the catalog had no plural names. A small new task adds them, plus a list the coverage page needs of what's on and what's "not yet".
- In safe mode, an emergency job whose address arrived late could still have passed the homeowner's details to the business. Now that path waits too, and tries again every 15 minutes until safe mode ends.
- A new task adds the page where a business agrees to texts after sign-up: when it switches to texts later, for each team member's own phone, and again after a phone number changes. Until then those phones get email, which is allowed.
## Fable's fourth group of pre-start checks for stage 5 (D-3880, November 16)
- The big alerts-and-digest task was too large for one task, so it is now four: the phone pushes and alert emails; the counts the owner flags need; the weekly digest and the flags; and the hourly vault-read check with the daily database-size check. Nothing was dropped.
- The automatic phone call for a critical safety alert is placed by the owner-tools task; the alerts task only asks for it.
- The business page addresses are now fixed: /business, /es/business, /business/help and /es.
- Open item for you, before launch: the business page's city business-license guide needs three settings filled in: the license cost, how long it takes, and the city's link. Until you set them, each part is left out, and with none set the guide is hidden.
- Nothing needs you now.
## Fable's checks of the new tasks and the fifth stage-5 group (D-3881, November 16)
- The switch that turns business texting on is stored in the app, but three places still hard-code it as off. A small new task makes every place follow the stored switch, and treat any read error as off.
- Spotting a business that texts the homeowner number ("get on your list") works from a phrase list in phase 1. The AI second opinion on those messages comes in phase 2 with the other AI writing work, since nothing in phase 1 calls the AI to read a message.
- The weekly digest's HELP lines move from the HELP task to the digest task, so the tasks run in a clean order.
- Business texting will turn on only when you switch it on, a separate business number is set, and the texting provider's written "yes" (date, reference and the answer) plus the business campaign reference are filed on the owner settings page. A new task adds that filing form and the check.
## Fable's checks of the newest tasks and the sixth stage-5 group (D-3882, November 16)
- The weekly digest task was heading past its size limit, so the counts it needs (no-shows, automatic activations and pauses, license-unknown counts, leaving answers and more) are now a small task of their own. Each line of the digest now says where its number comes from.
- Two addresses are named once each: the owner inbox (not-covered requests and the weekly digest) and the alert address your phone watches (pushed alerts).

## Fable's seventh group of pre-start checks for stage 5 (D-3883, November 16)

- An owner refund needed its own kind of refund record; a small new money task adds it before the refund page is built.
- The nightly backup export must be locked to a key only you hold offline. That needs one new encryption library (`age`, a common open-source one); the backup task will confirm it passes the security and license checks when it is built.
- The owner help page and its reply box, and the email-deferral figures on the scorecard, are now small tasks of their own so no task runs over its size limit.
- Nothing needs you now. Before the first real backup, the export needs a key pair whose private half stays offline, an item for the account checklist.

## Fable's checks of the remaining stage-5 tasks (D-3889, November 16)

- Open item: sending the pick code by email when the homeowner can't be texted is put off for now. Doing it safely needs its own locked storage for the email she gives in chat, kept apart from the email she may share with the business she picks. That is a separate plan change. Until then the pick code still comes by a Verify text, and a homeowner who has opted out of texts can't get a code on the quote page.
- The Confirm link in a business email asks for a code by text only. A business person with no phone that gets texts can't use that link yet; they sign in to the portal instead.
- The owner's "phone linked" email is sent without the phone's digits since December 25, 2026 (D-7657). You can approve the phone from that email or on the waiting-phones page.
- The full J1 and J2 journeys were too big for one task, so they are now three. A small test-setup task makes the time-jumping journeys (J3 and J4) run last, so they can't break other tests.
- A restore never sends money back by itself. A charge it can't match is listed for you, and the nightly money check refunds it.
- Nothing needs you now.

## Fable's pre-start checks of the remaining stage-5 tasks, group Y (D-3890, November 16)

- The consent text's character counts in the spec were left over from the old name; the texts themselves were right, so only the counts changed (289 English, 297 Spanish, still 2 texts each).
- Saving or changing a business's card, changing a notice or backup email address, the business team page and "Away until" each became a small task of their own, so no task runs past its size limit and no card detail is ever taken from a form.
- Your "re-send the release" button in the owner portal had no task building it; a new task adds it.
- The automated call for a critical safety alert now says only the alert kind and job number and never connects you to the homeowner by itself; the "Call from the Laftly number" button still does, on your press.
- After review: your "re-send the release" button only re-sends a release that already happened; it can never make a new one, so safe mode and a homeowner's CANCEL still hold. When a business holds a pick for 2 more hours, it is now also told the new end time by its chosen channels (the Away task does this).
- Nothing needs you now.

## Fable's checks of the stage-5 closers and the documentation pass (D-3891, November 16)

- The privacy sentinel test was too big for one task, so the browser-tamper test (changing a price or an ID in the page changes nothing) is now its own task. Nothing was dropped.
- The final code audit was far too big for one session, so it is now three audits (money, people and messages, web and platform) writing one report. Any Critical or High finding comes back to the plan for a fix before stage 5 is signed off.
- One more sign-up form now refuses fields it does not expect, and the quote form keeps accepting every field its page really sends.
- The owner guide now waits until every owner page exists, so it can name each one.
- The decisions summary is written in pieces whose size is measured when each starts. Ten are planned, but the decisions log is already big enough to need 12 or 13 and keeps growing, so the documentation audit counts how many are needed and the overseer adds the rest.
- The old review items you no longer need to see move to an archive in a task of their own.
- For the overseer: stage 5's sign-off is recorded by hand. Run it as soon as the stage-5 cleanup (T126) merges, from its and the audit's reports; the documentation pass waits for it, so leaving it until the end would stall the build.
- Nothing needs you now.

## Opus checks of the newest stage-5 tasks (D-3892, November 16)

- Your "re-send the release" button asks only for your normal owner sign-in, not a fresh code. The spec's list of actions that need a fresh code doesn't include it, and the button can only re-send a release that already happened. Say so if you want a fresh code there too; it is a small spec change.
- A card a business saves on the Confirm page is now saved the way the spec says, so the optional auto-confirm charge can use it later. Before, the task said the opposite. If the bank asks to check a payment, the card isn't saved, and the page says so.
- Two security tests moved into the server's own test folder, because the test folders are not allowed to reach the server code directly. Nothing they check changed.
- The full-journey tests now run after the other tests and with the background worker fully set up, so they can't break other tests and their "no texts sent" checks mean something.
- Nothing needs you now.

## Leftovers from the Opus checks (D-3893, November 16)

- The decisions summary needs 13 pieces today, not 10, so three more small tasks were added before the final documentation step.
- Reviews now run on Opus by default, as you asked; Fable is used only when a task has failed twice or an Opus finding is disputed.
- Nothing needs you now.

## Two flaky tests behind the site layout task's failures (D-3955, November 16)

- The site layout task (T101) failed twice, but its code was the same in every run. Two older tests had timing gaps: one finished before its last button press got an answer, and one pressed Tab before the page had moved focus where it should. A small new task (T559) makes both tests wait for those things. No test checks less than before. The site layout task is still on its last try and is left as it is; if that try fails, it will be set to run after the fix.
- Nothing needs you now.

## Three more big queued tasks split in two (D-3967, November 16)

- As you asked this morning, three queued stage-5 tasks that looked likely to run long are now two smaller tasks each. The requirements and tests are the same and nothing was dropped: the homeowner portal (T307 serves sign-in, the home page and the texts-off switch; T561 serves "Download my data" and the delete or copy request), the business account pages (T306 serves the complaints, emergency-email and notice-log pages; T562 serves "Why was I charged?"), and the five-year consent purge (T321 builds the texting side; T563 builds the daily sweep and the intake and phone side).
- The owner sign-in task (T303) was also on the list, but the runner had already started it, so it was left whole. The number T560 is left unused.
- Each new task's size estimate is now closer to what similar tasks actually produced, which was about twice their estimates. This changes no cost; it only makes the numbers honest.
- Nothing needs you now.

## The terms task's blocked check (D-3968, November 16)

- The terms task (T111) stopped because the legal-docs check bans the word "subcontract", but the required English paragraph in the Spanish summary says "There is no subcontract". The check now skips exactly that required English paragraph, and the not-a-contractor statement, in the Spanish summary only. The ban still applies everywhere else, including the Spanish wording. The terms task gets one more try once this change merges.
- Nothing needs you now.

## The kept-number task's blocked check (D-3999, November 16)

- The task that keeps each quote's number once shown (T361) stopped because other places still counted quotes the old way. If a later quote was shown first, the "couldn't take it" text could offer the very business whose pick just ran out; a "1 YES" from a homeowner who turned texts off could pick a different business than her text list showed as #1; and a pick already waiting could be mistaken for a different quote.
- The task is now two: T361 only stores the kept number, and a new task (T564) right after it switches every place that reads the number over at once, with a test for each case, so the numbers always agree. Both now fit their size limits. Four queued tasks that touch the same code now wait for the new one.
- Nothing needs you now.

## Delivery and coverage alerts (T105, D-3910, D-3911, November 16)

- A texting line alerts you when 6 of its last 50 texts or 11 of its last 200 fail; it clears itself once at most 6 of the last 200 fail, and the digest lists that. Only one such alert is open at a time.
- A town with fewer than 2 active businesses alerts you; a trade does only when it got a request this month.
- A trade that got a request but has no business at all alerts you too.
- Gaps: a license change that drops a business's job types is not counted until the next change touching that trade, and a town no business has ever served does not alert yet (D-3911). The overseer adds one small follow-up task for each. Nothing needs you now.

## The home and how-it-works pages (T102, D-3994 to D-3996, November 16)

- The home page and the how-it-works page are built, with the how-it-works page in Spanish too. Old directory links (`/categories`, `/events`) now open the home page instead of an error.
- The home page shows its three numbers (requests sent, typical time to the first quote, average quotes per request) only once 50 requests have had job cards sent. The 50 is a setting.
- The "Who runs Laftly" block says "this page shows when the owner is away", as the spec words it, but the home page has no away notice yet. Worth a look when the away notice is built.
- The Spanish wording is marked for native-speaker review.

## Test-coverage floors for money and privacy files outside the three main parts (D-3974, November 16)

- Every file outside payments, privacy and licensing that moves money, hands over or deletes personal details, or checks that a message really came from Stripe or Twilio now has its own test-coverage floor, so its tests cannot quietly shrink. Twelve already meet 95% and are held there.
- These measure lower today, so each is held at its current level less 2 points until its tests grow: `app/picks/src/unreachable_refund.rs` (87%), `app/picks/src/unreachable_steps.rs` (86%), `app/picks/src/release.rs` (81%), `app/picks/src/dispute_steps.rs` (83%), `app/picks/src/auto_confirm.rs` (83%), `app/picks/src/cant_take.rs` (81%), `app/portals/src/confirm_pay/` (70%), `app/portals/src/confirm_waiver.rs` (48%), `app/portals/src/data_download.rs` (81%), `app/portals/src/job_release.rs` (51%), `app/portals/src/business_left.rs` (64%), `app/server/src/release_sink.rs` (78%), `app/server/src/business_contacts.rs` (68%), `app/server/src/inbound_text.rs` (25%), `app/server/src/offdb_stream.rs` (21%), `app/adapters/src/signatures.rs` (56%), `app/adapters/src/payments.rs` (84%), `app/adapters/src/sms.rs` (56%), `app/adapters/src/storage.rs` (74%), `app/intake/src/purge.rs` (88%), `app/intake/src/conversation.rs` (84%), `app/businesses/src/complaint_holds.rs` (58%).
- Nothing needs you now.

## Releases wait in safe mode: a test rule widened by two files (D-4026, November 16)

- The task that makes releases wait while safe mode is on (T408) was stuck: an earlier automatic check said only the charge code may look at safe mode, written before any release code needed to. The spec says safe mode pauses both charges and releases.
- T408 now also owns that check and lets exactly the two release files look at safe mode, and the check now also fails if either release file stops looking at it, if they pass that look on to other code, or if any texting file touches the release code. Every texting file is still forbidden from looking at safe mode, so safety texts, STOP and HELP keep going.
## The homeowner portal's home page reads her details through the portal, not the server (D-4025, November 16)

- The task that serves the homeowner portal stopped because its plan told the web server to read her phone and address straight from the locked vault, which the privacy rules forbid: only the homeowner portal code may read a homeowner's own record, and only with her signed-in session.
- The fix keeps that rule tight: the portal code gains one small function that reads her last four digits, her address and whether texts are on, and the server just shows the result. No privacy check or test was loosened.
- Nothing needs you now.

## T523: the owner flags can tell a day-3 "no" from other check-in answers (D-4037, November 16)

- The task that builds the numbers behind the owner-portal flags stopped because the shared reader of the audit log gave back only which record and when, not which answer was logged, so it could not count the day-3 "no" and "other" answers its flag needs.
- The fix lets that task add the answer's code name (like `day3_no`, never anything personal) to the reader's results. Nothing that already uses the reader changes, and no test or privacy rule was loosened.
- Nothing needs you now.

## The terms task gets a fixed list of words its test must catch (D-4038, November 16)

- The task that drafts the homeowner and business terms used all three tries. Each time the drafts, fees and brand were judged right, but every new reviewer thought of one more way to say a forbidden idea (like "license fee" or "best") in English or Spanish that the test's word scan missed, so the task could never finish.
- The fix gives the test a fixed, written list of words and phrases to catch in both languages, each proven by a planted bad sentence. A reviewer who thinks of another phrasing adds it to a list for later instead of failing the task, but any forbidden wording actually in a draft still fails it. The list also now catches "partner" and "affiliate" wording. Nothing was loosened: "introduction fee by job size", never "commission", "vetted" or "best", and the Laftly name all stay required.
- Nothing needs you now.

## Fourteen queued tasks fixed before they start, and three waits removed (D-4044, November 16)

- Three checkers read the next big tasks before any builder starts them and found places where the plan would have made a builder stop: the alert emails had no email service to send through yet, help requests had no way onto the 9 a.m. and 3 p.m. phone list, a help email had nowhere to keep its words for the 30 days, the word "Hava" on the help and business pages would trip the brand check, and the web chat had no safe way to check the code without reading a locked phone number.
- Each is now spelled out in that task's plan. The web chat checks the code by matching a scrambled fingerprint of the number, so no part of the site ever reads the locked phone number, and the full number is never logged or stored outside the vault.
- Three tasks no longer wait on others they never needed (the consent-records task, the email-service task and the web-chat task), so they can start sooner.
- The alert-routing task (T204) is still one task but looks large. If it runs over, the plan already names how to split it.
- Nothing needs you now.

## The business step-up task is split in two (D-4045, November 16)

- As you asked, the task that serves the business "enter your code" page before team and billing changes is split: T364 now builds the code page itself, and the new T565 builds the role change, removal and monthly-limit changes behind it, with their tests. Nothing was dropped.
- The team page task (T544) now waits for T565; the other tasks that only need the code page still wait only for T364.
- Nothing needs you now.

## T523: every day-3 "no" is counted once, in the right month (D-4053, November 17)

- The second try at the task that feeds your monthly trade flags failed its review for two reasons, both real. First, when a job is connected, falls through with no answer, and is later connected to another business, the homeowner's later "no" or "other" was also being counted against the first month. Second, when a homeowner whose business contacts her by email texts NO at the day-3 check-in, that answer was not being written down at all, so it never counted.
- The plan now says exactly which connection an answer belongs to, and lets the task record that texted NO at the moment it arrives, once, even if she texts it twice.
- Nothing about fees, refunds or no-shows changes. The task is a little larger (one more file).

## The urgent audit findings are planned (D-4051, November 16)

- No more early-joiner price lock anywhere: old decisions that mentioned a lock now show that part struck when they are pasted into a task's instructions, and the legal-documents check now fails any draft that offers a price lock, a "founding rate" or similar.
- Four new fix tasks: texting CLOSE will actually close a job (T570); pressing 9 on the safety call can no longer be lost to a database hiccup, and the safety call cannot be turned on before this fix (T571); a child under 13 who gave a name and address has them erased (T572); texts to businesses will actually be sent, before business texting is switched on (T573).
- When a child under 13 is stopped, the name and address are also erased from any earlier job from the same phone, even one a business already paid to be introduced to: the rule for children has no exception.
- Your two remaining questions from the build now say Laftly and laftly.com instead of the old name.
- Nothing needs you now.

## The outside code audit, batch B: eleven small fix tasks (D-4052, November 17)

- Every remaining real item from the audit you shared was checked against the code. Eleven new tasks (T580 to T590) fix them before the stage-5 cleanup and audit.
- Money: an old fee-writing function that only tests use is labelled test-only and guarded by a new test so nothing can start using it; the card-security check no longer holds a database connection while it waits on Stripe.
- Texts: a failed or expired text no longer shows as "sending" for ever; a carrier "slow down" answer no longer uses up a text's retries; your call-back for a failed text is due in 24 hours when her job is urgent; and the "you now have N quotes" update text, which the audit showed was never actually being sent, now gets sent, at most every 3 hours, once after quiet hours, and never after the job closes.
- Spanish: the who's-calling text, the missed-call text and the pick review page follow her language once Spanish is switched on.
- Businesses: a refused sign-up keeps everything she typed; a double tap on "Send quote" shows the job page instead of "not found"; account emails stop going to an address that bounced; a license change that drops a trade now updates the coverage alert.
- One choice made for you: a business confirming an AI-read text quote after its 24 hours is too late, the same as typing one late.
- Not fixed, on purpose: three small performance items wait for the load test, and one audit item was not a real problem. Session start-up will read only a few fields of the build state instead of the whole file, once the docs-tidying task runs.
- Nothing needs you now.

## A changed business phone number needs its texting box ticked again (T373, D-4039, November 16)

- When a business changes a phone's number, the texting agreement given for the old number no longer counts. Job cards and notices for a business that chose text only go by email until someone ticks the texting box for the new number.
- A box shown for the old number and sent after the change is turned down, so a tick never counts for a number the person did not see.
- The leftover is closed (T777, D-5102): the list of phones that may get a sign-in code now follows the same rule. After a member's own extra phone changes number, the sign-in code goes to that member's email until the texting box is ticked for the new number.
- Nothing needs you now.
## Pre-claim checks of the audit fix tasks (D-4064, November 17)
- Before any of the new audit fix tasks start, Opus checkers read each one against the code. Their fixes are now in the tasks.
- Children: the under-13 stop was never actually called when a child texts their age, so it did nothing. That task now wires it in, so a child who says "I'm 11" by text gets the stop and has the name and address erased.
- Safety: a text like "never mind, I smell gas" still gets the 911 reply first; it never just closes the job.
- Licenses: when an ROC license lapses, the card drops the city-license line, but a handyman's card still shows "Not a licensed contractor..." as the rule requires.
- Two small test changes follow from rules already decided: one test now uses a fixed time inside the 24-hour quote window, and one expects no email to a member whose address is bouncing. Both tasks that make them get the stricter Opus review.
## T221: the legal and data pages (D-4027)

- laftly.com now has /terms, /privacy, /sms-terms, /your-data and /business-data, with Spanish data pages at /es/your-data and /es/business-data. The legal pages show the drafts as they are, with the "Draft" note and version line; nothing is published until your go.
- Before publishing you fill in the business retention days in the privacy policy; the business data page shows the same bracket until then, and a test keeps the two the same.
- The Spanish data pages are drafts for a native speaker to check before Spanish goes on.
- Nothing needs you now.
- Fix round (D-4031): a link in a legal draft that isn't a web, email, phone or on-site link now shows as plain text, so no draft line can become a script link. Follow-ups for other tasks, none needing you: the rules checker should flag the "print as HTML" marker outside the legal pages; the data pages need the AI provider's retention sentence and the switch-on date once the AI module shares them (until then they show the switched-on paragraph without it, never the "switched off" wording while the AI is on); three business-portal pages link `/terms/business`, which doesn't exist, and should link `/terms#business-terms`; the Spanish page footer is copied in three templates and should be one.
- T107 (D-4059): each Monday the app counts last week's opt-outs (Arizona time) against the people it texted; 3% of homeowners or 5% of businesses raises one alert for that week, listed in the weekly digest, not pushed to your phone. The dashboard (T108) will show the rates. Nothing needs you now.

## The web chat's send button and the 18-or-older line (T595, D-4174, November 17)
- The test run of the web chat at laftly.com/request found that the page refused every message a person typed: a security check meant to block forged forms read the form the wrong way and blocked real ones too. It never let a forged form through. A small new fix task, T595, corrects it and adds a test that sends a real message through, so this can't slip by again.
- The same run found the page doesn't say you must be 18 or older, which the consent rules require. T595 adds "You must be 18 or older to use Laftly." just under the consent text.
- After T595, the web chat's full test (T594) runs again. Nothing needs you now.

## T202: the Spanish home page and the business pages (D-4126)

- laftly.com/business now shows how fees work, the fee table, a made-up sample job card for each open trade and the "Who runs Laftly" block. /es/business and /es are the Spanish versions, marked as drafts for a native speaker to check. /business/help has a safety tip for people working alone in customers' homes.
- Open item for you: the city business-license guide on the handyman and no-license sample cards stays hidden until you fill in its cost, the time it takes and the city's link (settings `ASKHAVA_CITY_LICENSE_COST`, `ASKHAVA_CITY_LICENSE_TIME`, `ASKHAVA_CITY_LICENSE_URL`). No figure was typed in for you.

## More lanes? Not yet: idle lanes come from the smoke check, and T596 fixes that (D-4180, November 17)
- You offered more lanes this morning. The build is staying at 7: in the morning's numbers the 7 lanes averaged about 5.9 busy and were all full only 31% of the time, so an 8th lane would mostly sit idle too.
- Lanes sat idle because each new task waits for the runner's safety check of the latest main (13 to 22 minutes), and every time main moved during that check it was thrown away and started over. That cost about 4 lane-hours this morning.
- A new runner fix, T596, goes first: a check already running on the previous version of main is allowed to finish and counts, when everything merged since was already proven green. A failed check still stops the build exactly as before. It should win back about half of that idle time.
- Also changed (no code): plan and hand-off changes are brought up to date with main just before they merge, so they no longer force a fresh check.
- Finished tasks also waited in line to merge: each merge needs one round of checks (about 20 minutes), and the next task's round started about 7 minutes late on average because the runner only queued it during its next full session. A second fix, T597, right after T596, queues it as soon as the runner closes each merge, about 6 minutes sooner (roughly 5 lane-hours a day).
- Also: plan updates now land only right after a task merges or when nothing is waiting to merge. Today 11 of the 26 merge rounds were restarted by plan updates.
- Nothing needs you now.

## Your outside audit of November 17: what it changed (D-4196)
- All 29 findings were checked against today's code. Eight need work; the rest are already handled, were decided on purpose earlier, or are small enough to leave (each has a one-line reason in D-4196).
- Two planned tasks grow. T470 (the worker that sends stored emails) will also send a welcome or notice email that was held back because the day's email limit was reached, once the limit resets, instead of leaving it stuck. T518 (the Stripe alerts) also fixes a money mistake: if Stripe ever refused our key, the app would tell the business its card was declined; now it is treated as "Stripe can't be reached", which follows the 4-hour rule; you get an alert only if such failures go on for over 30 minutes. No money was ever charged wrongly by this.
- Six new small tasks: T599 fixes a test that failed by chance about 1 run in 65 (it cost one attempt today) and runs first; T600 makes four background jobs use the test clock so time-jump tests are trustworthy; T601 makes job-card sending read every business's service area in one go instead of one at a time; T602 hardens a timestamp check on incoming email; T603 fixes the page-speed report, which has never recorded a number, and a small latent bug in the simulator; T604 removes an unused second encryption library from the build.
- The README file still says "Ask Hava"; it will be fixed by the next change that touches it. Nothing needs you now.

## The weekly digest's readers split in two (D-4202)
- The task building the counts for your weekly digest (T528) stopped because an earlier safety test checks that only one file in the app can read why a business left, so the reason can never affect who gets jobs or what fees are. The fix keeps that test exactly as it is: the reading stays in that one file, and the digest asks it for the answers.
- The work was also too big for one task, so it is now two that can run side by side: T528 (alert and digest-tracking counts) and a new T605 (why businesses left, license-paused businesses, requests we couldn't cover, and no-shows). The digest itself (T524) waits for both. Nothing needs you now.

## T113: the texting campaign draft (D-4147)

- `docs/legal/twilio-campaign.md` is the text for registering the homeowner texting campaign: the settings, the description, the six sample messages (each copied from the real text it stands for), the Spanish steps and what happens if the campaign is refused. Nothing is submitted; you register it by hand when the account checklist gets there.
- One thing to know: the description no longer says people opt in by "replying OK", because texting in is the opt-in (D-419). Everything else is the wording from the changes file.

## A lint-tool security warning with no fix yet is excused, narrowly (D-4223, November 17)
- A new security advisory hit `picomatch`, a small file-matching library that our code-style checker (eslint's TypeScript plugin) uses. Every version of it is affected and no fixed version exists yet, so the automatic security check failed every task that touches the TypeScript tools (T115 already failed on it; 35 more were in line).
- It cannot reach customers: the checker runs only on the build machines and is never part of the live app, and the only patterns it reads are our own settings. The one "fix" npm offers is an older checker that does not work with our versions.
- The check now allows exactly this one warning on this one library, reached only through the nine lint packages that reach it today, prints it on every run so it stays visible, and still fails on any other warning. From December 17 every run prints a loud warning to re-check for a fixed version; it never fails on the date alone (that would turn the build red with nothing to undo), and the overseer tracks the re-check. When a fixed version comes out, the check says so and a small follow-up removes the exception. Nothing needs you now.

## The wording check gets a fixed list (D-4229)

- The test that scans every page, text and document for banned wording (T104) failed review three times. The scan itself worked each time; each new reviewer just thought of more ways to say a banned thing ("sorted by price", "we get a cut", "your number goes to the business"), and there was no end to that.
- The plan now gives the test one fixed list: every banned pattern, with a sentence that must fail and true sentences that must pass, in English and Spanish. It includes every phrasing the three reviewers found. Wording outside the list gets logged for later instead of failing the task. Banned wording that is really on a page still stops the task, list or no list.
- No requirement and no existing test changed, and all the real pages and documents pass the list today. A few true sentences are let through by name (the state agency "Arizona Corporation Commission", a business's own "shared inbox"), and a few true sentences that sit too close to a banned one must be worded another way. Nothing needs you now.

## The accessibility statement check and the email check get fixed lists (D-4240)

- The task that builds the accessibility statement page and the email checks (T115) failed twice. One cause was the security warning already handled in D-4223. The other was the same as T104's: each new reviewer thought of more ways to say "call us" ("request a callback", "use 711 to reach us") or more ways a test could miss an email with an empty plain-text part, and there was no end to that.
- The plan now gives both tests one fixed list. For the statement: the words that count as offering a phone line, a sentence that must fail for each, and the four true places where the statement already says "call" or "phone" without offering one (for example "A call to it hears a short recorded message asking you to text"). For emails: exactly what counts as a missing plain-text part, an image in place of text, or a link that says only "click here". Wording outside the lists gets logged instead of failing the task; a real phone offer on the page, or a real email without text, still stops it.
- No requirement and no existing test changed, and the real statement and all the real emails pass the lists today. One thing I noticed and left alone: the business notice email shows its link as the web address itself, under a line that names the job. That is readable, and I logged it as a note. Nothing needs you now.

## The premium polish layer (D-4246)

- You asked for "the things that really make a website look premium". The design spec now allows a polish layer on top of V6: softer layered shadows under cards, rounder cards, numbers that line up, a gentle press on buttons, one small arrow inside main buttons, and cards on the home and quote pages that rise into place once when the page first opens. Colors, fonts, the photo and every word stay as they are.
- Limits stay in force: nothing moves for people who turn motion off on their device, nothing loops, a new quote never makes the page jump, no text under 16 px, the stylesheet stays small (25 KB compressed at most), no JavaScript on site pages, and the home page's first view stays under 280 KB (it is about 190 KB of fonts, photo and page today). Speed is measured on every build; the 1.5-second load goal is reported, not enforced, as decided before (D-3292).
- Also in: one italic serif phrase in the home headline, small all-caps labels (the kicker, quote-card labels) with a little extra letter spacing, and a small external-link mark after the license, Google and Yelp links. The arrow goes on "Get quotes" and the chat's Send button, not on Pick buttons.
- Left out on purpose: the sample "AC repair, 3 quotes" card over the photo (text on the photo, and it could read as a promise of 3 quotes), a card around the home request box (the small-phone first screen has no room), the zoom on the hero photo, colored status chips (one card could look endorsed), pill-shaped links (our own copy check bans sticker-like labels, so the links stay underlined), the row of trust icons (it would add new words) a looping animation and a fade between pages (it would change what the automatic checks see).
- A future feature, not part of this work: a progress bar on the quote page ("3 of 5 quoted, open until 1:53 p.m.") needs those numbers on the page first. Say if you want it built.
- Eight tasks do the work (T606 to T613), each checked by a separate reviewer looking at screenshots at four screen sizes. Nothing needs you now.

## Fable's review of the polish plan (D-4252)

- You asked Fable to review the polish plan and make it exceptional and ADA-compliant. It found no certain failure in the design itself, and a handful of gaps in the plan. All of them are now in the tasks.
- Accessibility fixes: on the Spanish pages the header's English words are now marked as English, so a screen reader pronounces them right; the footer's Accessibility link waits until the accessibility page exists; cards, buttons and checkboxes keep real borders so they still show in Windows High Contrast mode, with a new automatic check for it; the open Menu on phones pushes the page down instead of covering it; Markdown emphasis on the legal pages no longer turns italic.
- New work, three tasks: the header itself (the four links, "Español" and the Menu were in the design but no task built them, T614); a proper "page not found" page, the browser-tab icon and a share picture for text links (T615); and faster repeat visits: fonts kept by the browser for a year, other files rechecked with a tiny request instead of downloaded again, and the stylesheet sent compressed (T616).
- Polish added: quote-page states such as "No quotes yet" and the pick error get a designed look with the same words; the "Who runs Laftly" facts sit as a neat row on desktop; the quote page prints cleanly; the hero photo gets a phone-sized crop. Dropped: the home page's rise-into-place motion (it finished before anyone scrolled down); the quote cards keep theirs.
- After you said "Do whatever fable says", the rest went in too: the home request box sits on a raised card on desktop (phones unchanged); DM Sans comes from one smaller font file, which also gives the small labels a true semi-bold; people who ask their device for more contrast get stronger edges and darker grey text; on a very short screen the phone photo shrinks so the form stays close. One suggestion could not be done safely: shortening the chain of stylesheet tasks, because most portal screens load only the main stylesheet. If a test stops the arrow going on "Get quotes" or "Send", that comes to you as an open item.
- For Gate B only: add one TalkBack pass on an Android phone and one pass at 200% text size to your VoiceOver script, and put the date of the last review and how it was done on the accessibility statement. Nothing needs you now.
- Help requests (T151): three plan items for the runner, nothing needs you. The help email's automatic reply and the code that hands each help email to T151's entry point belong to the email route task (T133), but its prompt does not say so yet. T151 went well over its 600-line size limit (about 1,460 lines). The new `ops.help_keyword` table (when someone last texted HELP) needs adding to the `ops` row of the architecture's locked table list.

## More checks get fixed lists before anyone starts them (D-4258)

- Four tests already failed review because each new reviewer thought of one more way to say a banned thing (D-4229, D-4240). Several tests not yet started had the same open-ended shape, so I gave them fixed lists now, before the first try.
- The statements test (T203) now has fixed lists for: pest control never advertised (only the license questions on the business sign-up form may name it); the fee never called anything but an introduction fee (no "referral fee", "lead price", "unlock", "subscription" and the like); no mention of your day job's employer or occupation (the line "The owner has a full-time day job." still passes); and no warranty or guarantee from Laftly ("a subpoena or a warrant" and "Laftly gives no warranty of any kind." still pass).
- The phrase test (T218) now has its own fixed list of invitations a text or email may never hold (refer a friend, discounts, surveys, "new feature", Facebook and the like), and fixed lists for promising jobs or a win rate and for "lock in your rate" style wording. Your terms' line "Laftly doesn't promise any number of job cards, quotes, picks or jobs." still passes.
- The Stage 0.5 page builder (T116) now has a fixed list of what counts as taking a request (any form, a text or call link, a script and so on); the help email link stays.
- The phone-number check (T159) will let the accessibility statement's "711 relay" through; 711 is the relay service for deaf callers, not a safety number.
- The other builder's part: eight more tasks got fixed lists (T121, T114, T229, T548, T533, T222, T593, T488); a ninth, T587, was already started before this change, so its list is held and used only if that try fails. One judgement call, and it is a requirement change (SEC-010, and its test row TD-SEC-05, edited in place): in T121, "every form and API input refuses fields it doesn't know" now names its exceptions: the signed webhooks from Stripe and Twilio (their signature is checked first, and refusing a field the provider adds later would make us drop real payment or text events), passkey sign-ins checked by the passkey library, and two links that already worked this way (the business sign-in link from an email and the homeowner's quote page link), which read only the few values they need and ignore anything a mail app adds. It also found a real bug, now part of T121: the business sign-up form quietly ignores fields it doesn't know instead of refusing them.
- The statements test (T203) tried once and stopped correctly: two required lines were missing from the site. The quote page must open with the full "Laftly is not a contractor and does not perform, bid on or supervise work. …" statement (today it has only the first sentence, at the bottom), and the home page's privacy line must say "Your number is never shared." (the Spanish home page and the copy plan already do). T203 now adds both lines itself, and the later design tasks keep them word for word.
- Apart from that SEC-010 exception, no requirement or test design changed, and every other real page and document passes the lists today. Nothing needs you now.

## Spot-review fixes: browser form posts, web-chat opt-outs and age, chat limits, charge rebuild (D-4292)

- **Every form on the site was refusing real browsers.** Because the site tells browsers not to send where a visitor came from, the browser marks its own form posts as coming from "null", and the site's cross-site check read that as an attack. The tests had been hiding it by faking the header. New task T643 makes the check trust the browser's own "same site" signal and, for older browsers without it, rely on the form's secret token; T644 removes the faked header from the remaining tests. Both go to the front of the queue.
- **The web chat ignored STOP and age.** Typing STOP (or cancel, or "stop texting me") in the chat after the code now opts the number out of texts, confirmed on screen; someone who says they are under 18 gets the same reply and closing as by text; the chat keeps the language of the first message (T645). The consent rules now list the web chat as one of the ways to opt out.
- **The chat's hourly limit counted everyone as one visitor** behind the hosting edge; it now counts each visitor's real address (T646).
- **Two small money-safety fixes** in rebuilding charges after a restore, so it reports correctly and cannot lock up against a payment check running at the same moment (T647). No money was ever at risk: both fail safe.
- Nothing needs you now.
- New safety net, T618: every 4 hours a small check on `main` looks for new security notices against the libraries the app is locked to. When it finds one it has not told you about, you get one GitHub issue naming the library and the fix, for your information only: the next plan change updates the lock before task hand-ins start failing (as happened three times on November 16 and 17). It never turns the build red and never stops work; it only tells. Nothing needs you now.
- T523, the counts behind your monthly owner flags, was too big to finish in one go, so it is now two smaller tasks (T523 and T619) before its last try; nothing changes in what you will see. Two more queued tasks were split the same way (the pilot scorecard, and the Stripe and health alerts) and several got clearer instructions, so they do not stall (D-4280). Nothing needs you now.
- Faster merges, five runner tasks (Fable's call, Nov 18): checks skip recompiling when the only new thing from main is plans or notes and the same checks already passed (T638); the runner skips a warm-up compile when the start check will be reused anyway (T639); the next task's checks start while the one ahead is still being checked, on a throwaway copy (T640, T641); and a free lane with work waiting gets a run started instead of sitting idle (T642). What counts as done does not change: every task still needs all three checks green on its final version. Nothing needs you.

## Spot-review fixes: safe mode, inspector and alarm licenses, license pauses (D-4310)

- **Home inspection and alarm systems take no requests at launch, until we can look up their licenses.** Today a business typing any Board of Technical Registration number at sign-up gets those job cards, and the homeowner's card says we checked the license on the Board's website. Nobody ever checks it, so that line would be false. From now on a typed number is kept but gives no card and no license line (T653); requests in those two trades get the "We don't cover ... yet" reply and are logged as demand for you. Your option: let inspectors and alarm businesses attest to their number the way pest businesses do ("This business told us ... Laftly has not independently verified this"). Say the word and that becomes a plan change; otherwise they wait for a real lookup, which is a later plan change. Until then the sign-up form still offers both trades and still takes the Board number, and the business gets no cards and no explanation why; if you'd rather it said "cards start once Laftly can check your Board record" at sign-up, that is a small wording change for the follow-up.
- **Safe mode now starts only on the alerts the rules name** (Stripe or webhook errors, the health check, a ledger difference, a suspended Twilio number, or a critical alert). A vault-read alert or an urgent call-back you have not acknowledged no longer pauses every charge after 24 hours (T652). Those alerts still push to your phone at once; pausing charges never stopped vault reads anyway. Open question for you, no action needed now: whether a vault-read alert should do something that actually limits reads.
- **Cards stop going to a business whose license check went bad or stale** (latest check not Active, or nothing fresh in 72 hours), so a homeowner never spends a pick on a business that can't confirm (T654). If the state list is down past 72 hours and lookups fail too, ROC cards stop until it is back; you get the list-failure alert before that.
- **License pauses now work both ways** (T655, T654): the state list now re-checks every ROC business each day, so the license date on a quote card is that day's check; a business whose license can't be checked is emailed (at 24 hours, or at once if it is already near the cut-off) and paused when its last good check is 72 hours old, the same moment its cards stop, and the pause lifts by itself with no review once a check shows Active; both show in your weekly digest's counts.
- Two small fixes: a second texting line's delivery problem is now alerted even right after the first line recovers (T652), and three more background steps follow the test clock so the end-to-end tests see reminders and auto-sends (T600). Nothing needs you now except the inspector and alarm choice above, whenever you like.
## Scout fixes: help form, notice emails, backups, HELP answers (D-4293)

- **Data delete or copy requests through the help form or the help email** now open a help request and point the person to the portal sign-in, where the texted code proves the number before anything is deleted or copied. The privacy rule already said signing in counts; nothing is deleted or copied without that code.
- **The help form gets an optional phone field**, so "no more texts" typed there can actually stop texts to that number; without a number, the page says to text STOP.
- **The business help page links "Get help"**, as the spec says; the plan's check had forbidden it.
- **Business notice emails would all have failed** once real addresses were wired in (the address read refuses to run inside a database transaction); T490 now reads the addresses first.
- **The nightly backup would have failed** on the app's database login, which cannot read the counters `pg_dump` needs. A separate read-only backup login is added, and the monthly test restore (now its own task, T648) runs on a throwaway database server, never the live one. When we set up hosting, that is one extra small service and two more settings.
- Nothing needs you now.

## Spot-review fixes: web chat names, child data, owner sign-in limits (D-4294)

- **The web chat could keep a homeowner's name with her job description.** If she answered the "name and address" question in the chat instead of by text, the answer skipped her private record and her first name could end up on the job card. T649 sends it to her private record, and also removes her name from chat messages the way texts already do.
- **When a child under 13 is stopped,** their photos and job words are now deleted with the rest of the request (T650).
- **Your owner sign-in gets three locks fixed** (T651): only a few tries at the step-up code before the session ends; strangers flooding wrong passwords can no longer lock out your passkey sign-in; and nobody can use up the passkey sign-in slots.
- Nothing needs you now.

## Night scout and spot-review fixes: chat and portal errors, address scrubbing, email bounces (D-4326, D-4327)

- **Forms now tell people clearly what went wrong and keep what they typed.** On the "Get quotes" chat, a mistake (an empty message, a bad number, a wrong code, or "we can't send codes right now") now shows the error at the top of the page, puts the screen reader there, marks the field and keeps her words and number, as the accessibility rules require (T656). On the business quote form, a missing package price now points at that package instead of always package 1, and a few fields that showed an error were not marked as wrong for screen readers (T657). Your owner sign-in still says only "That didn't work" so nobody learns which of your two factors was wrong.
- **The fee table on the business pages scrolls on a phone now** instead of being a stop for the Tab key that does nothing (T609, T610).
- **Addresses in Spanish or in ALL CAPS now get removed before job words are stored or sent to the AI.** "vivo en 3301 palo verde" and "WATER HEATER LEAKING 2150 MESQUITE" used to slip through; normal job words like "WATER HEATER 2 YEARS OLD" or "instalado en 2015" stay (T658).
- **Bounced and spam-complained business emails are not acted on yet (planned: T659, queued behind T133).** Nothing listens to the email provider's bounce reports, so a business with a dead address keeps missing job emails with no banner, and the "email reports silent" alert stays open. T659 will add a signed route that records them, marks the address returned and shows the banner; T784 then stops job cards and notices going to a returned address (D-5081). When the test environment is set up and again for Gate C, the Resend webhook secret must be set (the server will not start in Test or Live without it, as with Stripe) and the route registered in the Resend dashboard; nothing is created before then.
- **Emails that keep failing are handled safely** (T470): an email the provider refuses as invalid is dropped with an alert; a provider outage is waited out with growing gaps, and only an email still unsure after 23 hours is dropped (with an alert), so nothing is ever sent twice; a bad API key or unverified domain gives you one alert and the emails wait, but at most 72 hours, after which they are dropped with one alert (they may hold sign-in links, and a days-old job card is stale). Sign-up email addresses with spaces or commas are refused, so one address can never become two recipients (T661). The "Manage email notices" link in the failed-text email now works from an inbox (T580).
- **The future AI check on business quote notes can only ever see scrubbed text** (T660). Open item for you, no action needed now: the AI half of the quote-note check (flagging a note that runs down another business) has no task yet; today notes get the code checks only. Not added: an on-screen announcement after each successful chat turn, which the accessibility rules don't require and would need page script.

## Night spot-review fixes: call lines after a job ends, per-visit quotes, business job page (D-4338)

- **A business could still call a homeowner after the job ended.** The masked call line only closed when a business never called. Now it closes when she cancels (the business is told it doesn't count against them), when she answers a check-in with PROBLEM or NO, and for every other job 30 days after it opened (T662). Our choice: a check-in NO ("they never reached you") also closes the line, so a closed job never keeps a live line. The cancel close works at once; the PROBLEM and NO closes start working once jobs are moved to "connected" after the pick, a separate missing step that is being planned on its own.
- **Per-visit quotes ("$40 per visit, every 2 weeks") could never be picked**, because the quote form forgot the visit schedule. Fixed with a test that picks one (T687, phase 2; D-5534).
- **Open item, being routed separately:** the job page link in business emails (the job card email's link, and where signing in from a notice lands) leads to a page that is not built yet, so it shows "not found". Building it needs a test-harness change first; it is not in this batch.
- **The "Sign in" button on notice emails now has the same request limits as the sign-in form**, so nobody holding one link can flood a business's inbox (T382).
- Nothing needs you now.

## A confirmed job now reaches "connected", and the business job page gets built (D-4349)

- **Jobs never moved past "waiting for the business to confirm".** After a business confirmed and paid, the app shared the homeowner's details but left the job's status behind, so the day-3 and day-14 check-in texts never went out and the call-line closes from D-4338 could not fire. Now the Confirm tap moves the job to "payment pending" and the successful payment (or a free first win) moves it to "connected" (T663, T664). A payment that succeeds after the job has moved on is refunded automatically, as before, and the business is never marked as having "let the pick lapse" when it did tap Confirm.
- **The Confirm tap now re-checks the business's license and account**, as the spec says, before any charge (T664).
- **The 1-business-hour window to fix a declined card is unchanged**, and the job only goes back to the homeowner's other quotes once that hour (or the 4-hour Stripe-outage wait) is really over; while safe mode pauses charges, the wait is paused too. The job moves to "payment pending" only when a card is actually being charged, so a business with no card on hand or caught by a charging pause keeps its normal Confirm window. "Can't take it" and a business leaving still end the pick at any point, and any charge that lands afterwards is refunded (T663, T664, T669, T670).
- **Our reading:** while the payment is going through, the homeowner already sees "the business accepted your pick"; her details are still shared only after payment.
- **The job page link in business emails gets built** (T665, T666; "Not a fit for us" on it in T668). A business that confirmed lands straight on the homeowner's details. Open item: the page shows the job card, photos and counts, but not yet the homeowner's individual intake answers, because nothing reads them out yet; that needs its own task later.
- Nothing needs you now.

## The homeowner's text conversation gets wired past the consent text (D-4360)

- **Today a homeowner who texts us gets the consent text and then nothing.** The pieces for every later question exist (ZIP, trade, "How soon?", emergency or regular, the trade questions, photos, the card she reviews), but nothing calls them, so no job is opened and no business ever gets a card. Six new tasks connect them in the order the spec's "Intake order" table sets (T671 to T676; a re-sent START also picks the conversation back up), ending with the J1 journey test running the real conversation instead of a shortcut.
- **A trade with no active business takes no requests**: the homeowner gets the "We don't cover <trade> jobs yet" reply and the request is logged as recruiting demand (T679). A trade marked "Coming later" takes no requests either. You set the minimum to 1 on November 18 ("At least one active to open a trade"); T679 built 2 and T710 changes it to 1 (D-4421). You are still alerted when a trade has fewer than 2 active businesses. The minimum is a fixed value in the code for now; making it a setting you can change waits for a later change, because it touches code another queued task owns.
- **A business that joins, unpauses or ticks a new job type now gets the cards of matching open jobs** (T677).
- **The after-hours emergency tick is suspended after 2 missed night emergency cards**, as the spec says. To know whether a card was opened, the app now records each card email and when its Quote page was first opened from the email's own link (no tracking pixel) (T678). This also fills the business's notice log page, which was empty.
- **The homeowner's photo upload page gets served** (T674); it was built but no route served it.
- Nothing needs you now.

## Rules that were built but never switched on now have tasks (D-4361)

- **A homeowner who cancels after a business paid now gets that business refunded** when they never spoke on the phone (T680). A charge that lands after the cancel was already refunded by an existing path.
- **Businesses that quoted but were not picked are told**, and every quoter hears "This job is no longer active." when a job ends (T681).
- **The hourly "Reminder: accept job" emails go** while a pick waits for Confirm (T682), and a business on text that replies "YES 1042" gets the fee and the Confirm link back instead of silence (T683).
- **The open-cards email at the times a business chose, the monthly "missed cards" email** (with an off switch for the owner; the switch on the settings page comes later), **and the 90-day re-test email** get built (T684, T685, T686).
- **A sign-up waiting on an updated state record resumes by itself** once a new state list is in: Laftly looks the record up once and sends the next code only to the new contact, never the old one (T690).
- **A quote above an R-61 or R-62 project limit is refused with an explanation** (T687).
- **A call to the Laftly main number hears the greeting with "hang up and call 911"** instead of silence (T688). The accessibility page already promises that message.
- **Auto-confirm, once you file Stripe's written answer, actually charges a ticked quote picked with a code**, and a business whose tick was voided is told (T689).
- **Decided by Fable on November 18 (D-4425):** a business on text that replies "YES 1042" gets the Confirm link on that same phone, and the security code the Confirm page asks for also goes to that phone, so whoever holds the phone can confirm and pay, at every fee size. The one limit: a sign-in that starts from a texted Confirm link lasts 30 minutes instead of 30 days (T714).
- **Open item:** auto-confirm only works for a pick made with a code on the quote page; no task builds picking from the homeowner portal yet.
- **Decided by Fable on November 18 (D-4423):** who files a complaint about a business (the earlier open question, D-301 item 12). You do, with a "Count as a complaint" button on a check-in PROBLEM report (T721 to T713).
- Nothing new needs you now.

## A finished task could wait for ever to be merged (D-4392)

- **One finished task (T623, the business charge sign-in work) sat green and reviewed for over four hours without being merged**, holding one of the seven lanes. The runner brings one finished task at a time up to date with the latest code; T623 had its turn, but the code moved on twice before it could merge, its 45-minute turn ran out, and the rule then let it try again only when no other task held the turn, which with seven lanes busy never happens.
- **Fix, planned as T700 and claimed first:** a task whose turn runs out now goes to the back of the queue instead of out of it, so every finished task gets its turn in order, and no task holds the turn for more than 90 minutes. A task that is truly stuck still gives up the turn after 45 minutes. The cost we accepted: such a task takes another 45-minute turn once every round until someone looks at it, where today it lost the turn once.
- Our choice; nothing needs you now.

## Two crates could hold only one task at a time (D-4433)
- **The server and picks crate notes had grown so close to their size limit that the runner let only one task work in each**, while almost every task waiting to start touches the server crate, so five of seven lanes sat idle.
- **Fix:** the longer rules in those two notes now keep their first part (the rule and its requirement numbers) and point to the rest, which moved word for word to each crate's searchable notes file; a check confirms no word was lost. Each crate can now hold two tasks again.
- Our choice; nothing needs you now.
## Three older tests updated for the new texting order (D-4439)

- **The task that walks a homeowner's texts through the intake steps (T671) found three older tests that still expected the old order.** One expected a fresh job where the new order has already opened her job at her first text; one expected no stored text anywhere to contain a test word, but another (fictional) homeowner's own request now keeps that word, as it should; one checks that every new homeowner text is listed, and the new "That's 2 jobs" text is not listed yet.
- **Fix:** T671 may now change those three files, each only in the way the plan spells out; every other check in them stays. We checked that the second one is not a privacy leak: the name is still removed from the homeowner who gave it.
- **Also split in two:** the first try at that task came out about 60% bigger than its size limit, so the "That's 2 jobs" text and its ALSO and SPLIT replies are now their own small task (T711), right after it. Until T711 lands, a message naming two trades is handled as one job for the first trade.
- Our choice; nothing needs you now.

## Three tasks per area at once, as a trial (D-4440)

- **You said yes to letting the build work on up to three tasks in the same part of the code at once, instead of two.** The trial helps the server and picks parts only after their short guides are trimmed (D-4433, about to merge); the portals part stays at one task at a time until its own guide is trimmed after T200. Smaller parts can use the third slot now.
- If more than 1 in 3 merges needs a redo, first tries drop under 70%, or the checks start queuing, we go back to two.
- Your choice, recorded; nothing more needs you now.

## The longest line of remaining work in stage 5 got shorter (D-4447)
- **The longest chain of tasks that must run one after another fell from 37 to 23.** Three changes: the decision-log digest starts now, as you approved this morning; the home-page and site design work no longer waits behind the business-texting tasks (they only shared one file, and now take it in a different order); and one stale link, left over from a feature that moved to a finished task, was removed.
- The digest's check can't break other tasks' builds while new decisions keep landing: it runs only on a change to the digest itself.
- Our choice apart from the digest, which was yours; nothing needs you now.

## Three oversized tasks split, one flaky test made steady (D-4419)

- **The task that lets an emergency job's texts go out at night (T402) needed to read more code than one session holds**, so it is split in two: T704 does the job texts, questions and replies of the request conversation, and T402 then does the pick texts and the replies to a homeowner's own text. Same rule, same tests, just in two steps.
- **One automatic test that checks Laftly logs a failed license look-up, and never a business's details, failed once at random.** The way the tests listen to the log could miss a line. T705 gives those tests one shared, steadier listener; no test is loosened.
- **The safe-mode release hold (T408) and the quote-count update texts (T583) each needed more code and tests than one task may hold**, so their builders stopped. T408 needed about 1,140 changed lines against a hard limit of 800; T583 about 600 to 680 against 450 (limit 600).
- **Fix:** each is split by what it does. T408 becomes three: T706 (the payments check that clears a held release, with its money tests, which can start now), T408 (holding releases while safe mode is on) and T707 (the same hold for an emergency job's address step, plus the checks that a held release goes ahead once only). T583 becomes two: T583 (the update text, at most once per 3 hours, never on a closed or picked job) and T708 (texts held overnight merged into one at 8 a.m., emergency jobs at any hour, and a reviewer-found case where a second quote at night was never told).
- **The cost we accepted:** a few more tasks; between T408's and T707's merges an emergency job's address step is not yet held by safe mode, and the once-only checks land one task after the code; nothing is live before Gate C. T408 has one try left.
- Our choice; nothing needs you now.

## Your Nov 18 answers: one business opens a trade, and Fable's two decisions (D-4421, D-4423, D-4425)

- **One active business now opens a trade** (your words: "At least one active to open a trade"). The spec said 2 and the code was built with 2; a small task (T710) changes it to 1. You still get the alert when a town or a requested trade has fewer than 2 active businesses, because that is a warning to you, not a gate.
- **How a complaint gets filed (Fable, D-4423).** A homeowner's PROBLEM reply is not a complaint by itself. A new owner page, "Problem reports", lists every PROBLEM report from the last 30 days with its words; on each one you can press "Count as a complaint" and pick a kind (no-show, conduct, work or price, safety, other). That records the complaint as the spec already describes: the business sees the kind and date and can reply within 5 days, the homeowner gets the apology text with the business's phone and the state complaint link, and 3 counted complaints in 90 days pause the business. Pressing twice on one job counts once. A PROBLEM with a safety word still reaches your phone at 9 a.m. or 3 p.m. and is never counted unless you press the button. There is no complaint page for homeowners for now.
- **Limits to know:** the PROBLEM words are kept only 30 days, so a report older than that can no longer be counted. Counting a report that holds a safety word also puts the complaint itself in your next 9 a.m. or 3 p.m. push, as every safety-word complaint does. The homeowner's apology text comes later than the button (T713 is after the Phase 2 texting work), and a business with no main phone on file gets no apology text sent; you get a normal alert instead.
- **"YES 1042" by text (Fable, D-4425):** accepted as described above, with the 30-minute limit.
- Nothing needs you now.

## A request that names no trade waits for her next description after the ZIP (D-4428)

- **What happens now:** after the consent text she is asked her ZIP; once her town is known she gets the "We'll send this to the N businesses" line (or "We don't cover ... yet") right away when her first text named the kind of job.
- **The gap:** if her first text named no trade we know ("Hi, can you help?"), she is asked her first name and address right after the ZIP, and her job opens only once a later text names a trade; the question that would ask her ("Is this mainly 1) plumbing or 2) heating/AC?") has no approved wording yet and comes with the trade questions in a later task (T672).
## The portals crate could hold only two tasks at a time (D-4480)
- **The portals crate notes were too long for the runner to let a third task work there**, while twelve waiting tasks all touch portals.
- **Fix:** a few standalone rules and one background sentence moved word for word to the crate's searchable notes file, leaving each remaining rule whole; a check confirms no word was lost. Portals can now hold three tasks.
- Our choice; nothing needs you now.

## The texting conversation task was cut into smaller pieces, with its gaps named (D-4441, follow-ups to D-4439)

- **The first try at wiring the homeowner's texts past the consent text (T671) came out about 60% over its size limit, and its review found four places where a conversation would stop dead**: a short first text like "need plumber" never got a job; a text naming no trade got nothing after the ZIP; an "alarm keeps beeping" text never got the ZIP question after "just chirping"; and "SAFE" after the ZIP question was taken as a wrong ZIP.
- **Fix:** T671 had already finished, and the two-jobs task (T711) had started, on the earlier plan, so two follow-up tasks correct what they built: T715 (the stalls above, plus a check that nobody who opted out gets a question) and T717 ("That's 2 jobs" comes right after the ZIP question, ALSO and SPLIT reliably start the second job, and nothing happens during a 911 hold). Later tasks add the "Which fits best?" question and, when her words name no trade, one question asking what she needs done (T716), and the second job's own questions and card (T718). The main J1 path is two tasks longer than the earlier plan (D-4439).
- **Three older tests** needed small updates for the new order; we checked each one, and none hides a privacy leak (the test that looks for a stated name still checks every table).
- **Our reading, for your review:** the spec says a one- or two-word text never opens a job. We read that as "a short text never opens a job by itself"; a short first text like "need plumber" still gets its job once the ZIP is checked, the same way the one-word ALSO starts a second job.
- **New wording, for the copy panel:** the question for a text that names no trade ("What do you need done? A few words is enough.") is a draft. Until the AI reading is on, such a text is asked, not told "We don't cover that yet".
- **A request that never gets a job now times out like any other** (T719): a reminder after a day and a close after three. Because such a request has no request number yet, the two texts are new drafts of the usual ones without the number, for the copy panel.
- **Open item:** the numbered "Is this mainly 1) plumbing or 2) heating/AC?" question only comes up when the AI reading and the keywords disagree, so it waits for the AI work (T299); no task builds it yet.
- Our choice; nothing needs you now.

## Spanish "That's 2 jobs" text, for the Spanish reviewer (D-4486)

- **What it says:** "Laftly: Son 2 trabajos. Empezamos con {trade}. Responda TAMBIÉN para empezar también con {business}." It goes to a homeowner whose first text names two kinds of work.
- **For the reviewer:** `{trade}` is the first kind of work and `{business}` is the second kind of work (for example "plomería"), not a business name. Please check the sentence with a kind of work in that spot.
- Our choice; it waits for the native-speaker review like every Spanish text.

## The refund page shows only the charge's own dispute (D-4506)

- **The step that builds your refund page (T205) stopped:** the page must show the dispute on the charge you are looking at and let you say "I submitted this dispute's evidence in Stripe myself", but the payments code could only list every dispute at once and record that press by dispute number alone.
- **Why it mattered:** one press on the wrong dispute would have stopped that other dispute's automatic evidence, charged the $15 countering fee to the wrong business, and left the right dispute waiting.
- **Fix:** a small new payments step (T722) adds a list of one charge's disputes and a press that refuses any dispute not on that charge and writes nothing; T205 then uses only those. No change to fees or what you see beyond the narrower list.
- Our choice; nothing needs you now.

## The business sign-up in Spanish, for the Spanish reviewer (D-4561)

- **What changed:** a business that comes from the Spanish business page now gets every sign-up screen in Spanish, from the form to the "you're signed up" screen. Each screen says the Spanish is a draft waiting for a native-speaker review.
- **For the reviewer:** the Spanish words are in `app/portals/templates/es_business_signup.html` and `app/portals/src/business_signup.rs` (`ES_WORDS`, `ES_MORE` and the `es_` lines). The agreement beside the tick box stays in English, because that is the exact text saved with the sign-up; a Spanish line above it explains it.
- **Still in English on those screens:** trade names, a few refusal messages about links and license numbers, and the business terms page. They are logged for a later step.
- Our choice; it waits for the native-speaker review like every Spanish page.

## A two-word text like "sticky door" would have been turned away (D-4602)

- **The gap:** a homeowner whose whole first text was "sticky door" would have been told "We don't cover that yet" after her ZIP, even with handyman businesses on Laftly that do that job. The short text kept no words, so the step that counts businesses saw no job type and found nobody.
- **Fix:** the follow-up task T716 now keeps the job type such a text names (as a code, never her words) and counts the businesses for it, with no extra question. A new small task, T723, handles a homeowner who answers "Not sure" to "Which fits best?" (or a trade like pool repair that has no such question): the request goes to the businesses that cover every option; if none covers them all, she gets a new text asking for a little more about what's wrong or a photo (draft wording from the spec, for the copy panel), and you get the usual "no business covers this" email. She is told "We don't cover that yet" only when no business covers any of the options. T715's test now checks only that one job opens after the ZIP.
- **The monthly "not covered" count:** each time she gets that "tell us a little more" text, the request counts once toward the month's not-covered number in your email and in the recruiting list, even if her next text then finds businesses. We chose this so the count matches the emails you get.
- Our choice; nothing needs you now.

## A gas pool heater or water heater job could have lost its license check (D-4618)

- **The gap:** under D-4602's plan, a request like "pool heater" or "water heater leak" would have lost its licensed-only job type the second time its job types were read, so the count and the card could have reached a business without the license that job needs.
- **Fix:** T716 adds one small reader so those licensed-only job types are kept every time, and its tests check it; T723 reads the same way and names the row that marks a job type as "not certain".
- Our choice; nothing needs you now.

## Safe mode now starts only on the serious alerts the spec names (D-4310, D-4676)

- **What changed:** safe mode (charges and releases paused) now starts only when a payment-error, app-down, ledger-difference or suspended-number alert, or a critical alert, waits 24 hours after reaching your phone. A texting-delivery, email-limit, unusual-vault-reading or call-back alert no longer starts it. A business-line texting drop is now alerted even if the homeowner-line alert was just cleared.
- **Accepted risk:** an unusual-vault-reading alert you leave for 24 hours no longer pauses charges; safe mode never stopped vault reads anyway.
## Thirteen wiring tasks from the November 19 sweep (D-4727)

- **The gap:** some finished pieces were never connected: "2 YES" texts did not pick, the quote page had no "updates by email" choice, several business portal buttons (auto-confirm, withdraw a quote, leave, service area, shared inbox, contact card) posted to pages that do not exist, the owner's AI switch had no page, owner settings errors were not shown accessibly, and two owner actions were not logged.
- **Fix:** tasks T728 to T739 and T741 connect each one, with tests; nothing changes for homeowners or businesses until each lands.
- **Cleanup note:** the `business_pick_waiting` text has no sender and looks replaced by the pick-notice emails; it can be removed in a cleanup.
- Our choice; nothing needs you now.

## Queued emails now go out, and one help reply has no address yet (D-4670 to D-4673)

- **What changed:** job cards, picks, receipts, reminders and homeowner emails that were stored but never sent now go out once a minute through the email provider, each once. An email the provider turns down, one tried for 23 hours without a clear answer, or one waiting 72 hours is dropped with an alert to you; an email to someone removed from a business, or to a business that left, is dropped unsent. The one exception: the "your notice email changed" warning to a business's old address still goes once the day's email limit resets, since that warning is what protects the account.
- **The gap:** the "Got it" reply to a business's Get help form is stored under the team member's record, not their email, so it is dropped instead of sent. The fix belongs to the help form's task (queue it to the member's email with the business named).
- Our choice; nothing needs you now.

## The safety voice call switch is now on your settings page, still off (D-4721)

- **What's built:** your owner settings page shows the safety voice call switch. It is off. Turning it on asks for the date and reference of your TCPA attorney's written approval and a fresh code from your authenticator app; turning it off asks for the code too. Every change is logged without the reference.
- **What it changes:** from the moment it is on, new homeowners' first text includes the recorded-call sentence, and a gas, smoke or fire text while our texting is down can get one recorded call. Off again, both stop with the next message.
- **Not covered yet:** the web chat's welcome text never mentions the recorded call, even with the switch on. That chat part belongs to another module and needs its own small change.
- Our choice; nothing needs you now.

## Fable's first restart batch: ten new tasks and four widened ones (D-4748 to D-4750)

- **What will change:** a text opt-out keeps working after the phone-lookup key is replaced, and an old key can finally be retired (T743; Gate C now waits for it). Closing or cancelling a job ends a pick still waiting to be accepted or paid, and its payment is cancelled (T744). Businesses see the homeowner's answers on the Quote and Confirm pages (T745, T746), and a returning homeowner's second job from an "ALSO" text gets the $0 repeat-customer fee it should. Choosing "emergency" by text now gives the 60-minute emergency windows (T747). An unused business text is removed (T749).
- **Help form:** until it asks for an email address, its "got your message" screen stops promising a reply (T748); then the form asks for an email and the owner's reply goes there (T740, T742).
- **For you to review later:** the privacy policy draft gains "An opted-out number is kept as long as needed to honor the opt-out." (T750), and a Spanish draft of the home page's texting consent line is written for a native speaker to check (T725). Neither is published or shown until you say so.
- **Test tools:** the payment test stand-in learns to remove a saved card (T751), and an old catalog comment saying "2 businesses" is corrected to 1 (T752).
- **Dates noted:** the picomatch exception is re-checked December 10; the pacer is re-measured 48 hours after its fix lands.
- Our choice (Fable's decisions); nothing needs you now.

## Fable takes the retries, and the next tasks in line (D-4761)

- **What will change:** a new runner task (T753) lets a task be assigned to Fable and sends any task that failed once to Fable for its next try; if Fable refuses or runs out of usage, Opus takes over without losing a try. The next tasks claimed are, in order: T724, T753, T726, T727, T748, T740, T742.
- Your instruction (Nov 19); nothing needs you now.

## Shorter path to Gate C, and three payment fixes (D-4762, D-4763)

- **Faster order:** a few tasks were waiting on others only by habit: the Twilio voice sandbox, the AI and security scans of the test site, the cancel refund and the three-part code audit now start sooner (the audit parts run side by side). Nothing is skipped.
- **Payment fixes:** a business owed a free introduction after its card page opened a payment is no longer stuck (T754); a payment Stripe reports that we can't match now alerts you instead of only being logged (T754); an auto-confirm pick that should be free charges nothing and waits for the business's normal Confirm (T689).
- Our choice (Fable's findings); nothing needs you now.

## Texting fixes from the opt-out audit (D-4764)

- **What will change:** a text of "STOP ALL" (with a space) now stops all texts, as "STOPALL" does, and Spanish opt-out phrases typed with accents from any phone are caught (T755). A text waiting for the morning is dropped if its job closed overnight, each queued text is checked against the clock at its own send moment, and a business phone from another time zone gets that zone's quiet hours too (T573, T744).
- **Left for later:** "stop please" still does not count as an opt-out (the rule says a text must be only the opt-out word); say if you want that changed.

## Two privacy fixes from the privacy audit (D-4765)

- **What will change:** the filter that removes phone numbers and emails before a business or the AI sees a job description now also catches a number split by "and" or "y", "gmail . com" written with spaces, an encoded email and spaced number emoji, while leaving "2 and 3 bedrooms" alone (T756). "Delete my data" now also deletes the words of her problem and help messages at once, instead of within 30 days (T757).
- Our choice (Fable's findings); nothing needs you now.

## Shorter path: docs tidy-up moves after the account setup, and AI budgets no longer wait for the war games (D-4771)

- **What changed:** the tasks that tidy the code notes and guides for future AI sessions now run after your account checkpoint and before the handover pack, instead of before the checkpoint; the AI-cost limits no longer wait for your war-games go (the war games themselves still do). The longest remaining chain drops from 42 tasks to 34.
- **Risk:** notes written after the tidy-up could undo some of it; a final cleanup pass before the finish catches that.
- Fable's decision, as you asked; nothing needs you now.

## Intake fixes from the intake audit, one for safety first (D-4777)

- **Safety, first in line:** Spanish texts like "huelo gas en la cocina" or "huele a quemado" now get the 911 message, as the English ones do; "calentador de gas no funciona" still does not (T758).
- **Licences:** a request such as "handyman needed, breaker panel keeps tripping" no longer counts handymen without an electrical licence, and "water heater" keeps its job type in the count (T716).
- **Smaller fixes:** a "Close which?" question no longer stays open forever, "never mind" with no job now gets a reply (T759), and a second job opened with "ALSO" before the ZIP now gets its coverage answer (T760).
- Fable's findings; nothing needs you now.
- **Nightly backup (T109):** the app now makes a nightly encrypted copy of the database at 3 a.m. Arizona time, locked so only your offline key can open it, and the owner health page shows when the last one was stored. Before the test project runs it, two settings are needed on the worker only: the export's public key and the backup role's database address. Nothing needs you now.

## A planning snag in the payment-flow task, fixed without loosening any check (D-4788)

- **What happened:** the task that moves a job through "Payment pending" (T663) stopped on its first try because its plan asked it to add a coverage threshold that the existing coverage test does not allow. Two later tasks (T664, T680) had the same problem.
- **Fix:** each of the three now proves its new payment code is at least 95% tested in its report, and one small follow-up task (T761) then locks those thresholds into the coverage test, raising them, never lowering any.
- Our choice (Fable's review); nothing needs you now.

## A hand-in snag fixed (D-4796)

- **What changed:** some finished work was held because the worker's commit did not show in its log; workers are now told to commit in a way that always shows, and a held hand-in that cannot pass now says so at once (T762, first in line). It also prepares the build sessions to run tasks on Fable, which is switched on in a later change once this lands.
- Fable's decision; nothing needs you now.

## Scope freeze, and fixes to tasks about to start (D-4822 to D-4824)

- **Scope freeze (your words, Nov 19):** from now, a new task is added only when a task cannot finish without it or for a real money, privacy, consent or safety problem. Everything else goes on the post-launch list below.
- **Fixes before they start:** four tasks about to be picked up had instructions that could not pass their own checks (the intake step order, a contact-card download, a data-request screen); their instructions are corrected, and a few smaller wording fixes were made (D-4822). A test that failed about once in a hundred runs because two tests used the same fake phone number gets a small fix first in line (T763, D-4823).
- Our choice; nothing needs you now.

## Post-launch list

Items kept for after launch under the scope freeze (D-4824). Each is a note, not a task.

- **Moving keyword reads an in-state move as in-town (D-5178):** with AI off, "movers" reads "in-town move" even for a move to another Arizona town; and a two-word first text ("interstate movers") keeps no words. Both accepted.
- **Out-of-state moves the refusal cannot see (D-5178):** with AI off, a first text that names no trade is never kept, so "relocating to Las Vegas" followed by the trade answer "movers" is carded; and "Need movers" (two words) gets the not-covered reply and a demand row even though a mover is active.
- **Trade-only texts with AI off (D-5178):** With AI off, any trade-only text (e.g. 'I need a plumber') reads `<trade>_other`, which no category lists, so it is never carded in any trade (found by Fable in the T776 diagnosis, D-5178); needs a decision before launch with AI off.
- **Code digests coverage:** the digest tasks (T556 to T558) cover about 0.9 MB of the about 1.58 MB of code to summarise after D-3357; T514 or T142 weighs whether that matters before the handover.
- **Open PaymentIntents at Stripe (D-5158):** Ended picks leave their unconfirmed PaymentIntent open at Stripe (all `end_intent_unless_charging` callers and `end_pick`). No funds are held. A late success after a declined attempt is auto-refunded (FEE-021); one on an intent that was never attempted is not released and raises one High alert, and you refund it in Stripe. They show as Incomplete in the Stripe dashboard. If a late success lands on the ended intent while a $0 release is held in safe mode, `held_release` takes the paid path and answers `PickEnded`: the charge is refunded but the business is not released; accepted as rare. Recommended first follow-up after T754 merges (D-5240): a best-effort cancel, reason `abandoned`, of the intents zero-fee or ended picks leave open. Stripe's docs: an unconfirmed intent holds no charge or authorization; it never expires on its own (the 7-day expiry is only for `requires_capture`); anyone with its `client_secret` could still confirm it from a browser; cancel works in both unconfirmed states, is final and has no documented fee.
- **Scrollable tables on finished pages (D-5159):** the tables in `scorecard.html` (two), `money_view.html` and `intake_report.html` are not yet wrapped in a focusable scroll region as the business page's fee table is; their tasks are done, so the one-line wrapper waits for after launch.
- **Keyword reading with AI off (D-5160):** all other open categories remain unreachable by keyword with AI off; bare "moving", "turnover", "snowbird" and "vacation rental" were left out to avoid false two-job reads; the narrowed Spanish phrases also leave "ayuda con la mudanza" and golden row local_moving-10 ("busco mudanza") unread with AI off, accepted.
- **"Never mind" with no job (D-5161):** a homeowner who texts "never mind" in a request that has no job yet still gets no reply; a reply needs a new English and Spanish template pair. Also still open: a lone open job number or ALL sent later, with no worded reply in between, still closes a job after "Close which?".
- **Call log on the released job's page (D-5162):** the page shows the real job number but still says "No calls yet." even when calls exist (BIZ-035). Stripe dispute handling (FEE-022) does not depend on the page.
- **Returned mailboxes and card notices (D-5165):** some card notices (`app/picks/src/aftermath.rs:213`) still go to a mailbox marked returned; fixing that needs the notice email sender (`notice_emails.rs`) changed too.
- **Card-step texts ignore a Spanish switch-off mid-request (night overseer, November 21):** the card preview, cards-out and T776's card-step refusal read with `spanish_on: true` (`app/intake/src/summary_step.rs:105-109`, `app/intake/src/cards_out.rs:542`), so a request stored as Spanish still gets the Spanish text if the switch goes off after it opened (TXT-039). The `tell` path honours the switch (`order_dispatch.rs:802`). Fable judged it low; a fix reads `askhava_messaging::api::spanish_switch` at those steps.
- **Keyword-only mode limits (D-5214, D-5215):** Laftly launches with the AI on; keyword-only mode is the fallback for an outage. Its known limits stay for after launch: token-set and synonym matching; narrowing the broad words door, leaking, clogged, ac and panel; with AI off, GoOn without a question; the silent wait after two missed trade questions; and the rest of the 388 outside-research phrases (42 vetted ones go in with T716).
- **Termite report: old placement in the trade notes (D-5216):** the home-inspection trade notes (`docs/catalog/trade_kb/trades/home_inspection.yaml`, its `wdiir` job type, and `docs/catalog/trade_kb/test_set.csv:145`) and the comment at `app/licensing/src/tests/prop_rules.rs:198` still describe the termite report under home inspection; nothing runs them, so they are left for after launch.
- **Termite report statute checked (D-5216, D-5239):** an outside fact check confirmed A.R.S. 3-3633(A) and A.A.C. R3-8-201(E)(4): only a pest applicator certified in wood-destroying organisms prepares the report, never a home inspector. After T790 merges, consider letting a pest business with only the "wood-destroying insect inspection" category, as well as the treatment category, receive the termite report.
- **Spanish style notes for the paid review (D-5222):** from the first AI back-translation: "el dueño" reads as male; "PARAR para salir" is stiff; "Se canceló su suscripción" can sound like a paid plan; "Por ahora seguimos en inglés" is vague. These wait for the professional review (CON-018 and CON-031 pin the first two).
- **Duplicate `under_18` in es.json (D-5222):** `app/messaging/templates/es.json` holds the `under_18` key twice (`:75` and `:213`), so the second copy wins when the file is read; T791 changes both, and a later cleanup removes the first.
- **List-Unsubscribe on card emails (D-5231, your call: "Defer to post-launch"):** TXT-045's List-Unsubscribe and one-click headers on job-card and open-cards emails are not built; T147 was recorded done with them, so TD-TXT-27 is unmet until a later task adds them.
- **Call log on the released job's page (D-5162, D-5652):** the page now shows the real job number, but its "Your calls on this job" list (BIZ-035) still says "No calls yet." even when calls exist; filling it is after launch.
- **Other business emails at night (D-5230):** T793 holds only business notice emails at night; the open-cards digest, check-in and coverage emails to businesses are not yet checked against the night window.

## The monthly backup test checks the backup's record (D-4835)

- **What changed:** the monthly test restore (T648) cannot read the stored backup file back (by design, the storage key can only write it), so it now checks the backup's own record instead: the last nightly backup succeeded, is recent, and has its size and fingerprint recorded. Its first run waits until after the first nightly backup, so a new setup does not raise a false alarm.
- Our choice (Fable's review); nothing needs you now.

## The Confirm press and a business with no stored ROC check (D-4897, November 20, open)

- D-4897 (Fable, Nov 20): at the Confirm press, a business with no stored ROC check is refused only when the job's category needs an ROC licence; city-list and other-agency trades (no ROC number) still pass on account, end and bond dates. Say if you want every press to need a stored check.

## Business texting: an early read-spike alert is expected (D-4913, November 20)

- D-4913 (Fable, Nov 20): in the first two weeks of business texting, an hour with more than three business texts raises one High read-spike alert (no 14-day baseline yet); expected, the same as notice emails.
- D-4830 to D-4832 (T672, Nov 20): texts now go on after the coverage line to "How soon?", the emergency-or-regular choice and the trade questions before the name and address. A day answer that is not a weekday ("the 25th") is accepted but only weekdays reach the card for now.

## Monthly test restore: one more database service to add (D-4846, November 20)

- D-4846 (T648): the monthly test restore needs a second, empty PostgreSQL 16 service in each Railway project (test and live), reachable only on the private network, and its admin URL set as `ASKHAVA_RESTORE_ADMIN_URL` on the `worker` service only. Without it the worker will not start in test or live. Nothing is kept there: each run makes a database, checks it and drops it. A failed run shows as one High alert in the digest and never starts safe mode.
- D-4733 (T530): the owner portal has a new page, `/owner/help`, that lists open help requests and lets you reply to one. For now a reply only goes by text, and only to a homeowner who has texted us; for a business or an email asker the page says the reply must go by email and sends nothing (email replies come with T740). Replies sent at night wait until 8 a.m. Closing or reopening a request there is not yet written to the audit log.

## Restore drill: what the operator runs (D-4971, November 20)

- D-4971 (T206): after a real loss, the restore is three hand steps and one command. Fetch the newest export from storage, decrypt it with the offline key on a machine that is not the app host, run the role set-up on the fresh database, then run `server replay <file> <object name> <backup time>` with the worker stopped. It waits if Twilio or Stripe is down, sends and charges nothing, and raises one alert listing anything it could not match for you to call about. T117's runbook will spell the steps out.
- D-4972 (T206): the drill's printed summary now shows how many replay rounds ran and both charge counts (booked now, already booked). If a vendor failed partway and the replay ran again, charges the first round booked show as already booked; the ledger is right either way, only the split between the two counts is approximate.

## Open-cards email language (D-5017, November 20)

- With no stored team-member language, the open-cards email goes in English. Say if it should follow the business's language setting instead.
- Confirm reminder emails reuse the pick notice's words under a "Reminder: accept job" subject, and an emergency pick's one reminder is never worded "Last reminder" (D-5034). Say if reminders should get their own wording.
- The card a homeowner reviews before it goes out (T673, D-5040) holds her own words, the trade, town and timing, but not yet her answers to the trade questions, photos or "Needed by <day>"; a long card's link goes to her quote page. Say if either should change before launch.
- T743 (D-5013): an old index key version cannot be retired while an opt-out is listed under it for a number no contact still holds; the retirement refuses and names only a count. None should exist (the phone is kept while listed, D-079). Say if such a listing should ever be removable by hand.

## Privacy policy: opted-out numbers (D-5049, November 20)

- The privacy policy draft now says an opted-out number is kept as long as needed to honor the opt-out. The sentence waits for your publish; nothing published has changed.

## Confirm press: license re-check and the move to Payment pending (T664, D-5002, November 20)

- A business whose stored license check is stale or not Active, or whose account is not Active, can no longer confirm: the press charges nothing, the pick ends, and the homeowner gets her backup or the "choose another quote" text. The business sees the existing "This pick can't be confirmed anymore. Nothing was charged." line; no new wording was written.
- A job now moves to Payment pending only when a charge is really attempted (or at once on a $0 Confirm), so a press with no card, or during a charging pause, keeps the business's full Confirm window.
## Header Menu: the open list spans the header's width (D-5059, November 20)

- On phones and tablets, the open Menu's links take a full-width row under the header instead of the reference's 280 px panel on the right. The links, order and wording are unchanged. Say if you want the narrow right-hand panel instead.
- On a phone, a business portal page's header takes two rows: the wordmark, "Get help" and "Español" on the first, the Menu button on the second. The four items do not fit one row under 372 px, and "Get help" has to show at every width (T614, D-4944).

## Outside code review, 40 findings (D-5081, November 20)

- An outside reviewer read the code and listed 40 findings. Twelve were not defects or were already decided. Four were already planned (T135, T236, T646, T659).
- Eleven new tasks and one change to a planned task fix the rest that matter before launch. The first three run ahead of everything else:
  - T775: a homeowner who answers a check-in with "PROBLEM gas smell" now gets the "call 911" text first. Before, she got only the check-in reply.
  - T776: a move out of Arizona and a "collect the rent" home-watch request are refused, as LIC-017 and LIC-018 say. Before, they got cards. The move check reads her words for another state or a nearby out-of-state town (Needles, Laughlin, Las Vegas and others). The list is in the task; say if a place is missing.
  - T777: a sign-in code is texted only to a number that has its consent tick (D-5117 took the owner's approval out of this task; see the note below).
- Still open after this, for you to weigh:
  - The moving questions have no "to or from another state" answer. Adding one is planned once the trade-question step is built (after T723). Until then the move check rests on her own words.
  - Left for after launch, all low: sign-up double submit (F22), a refused email retried with a misleading error (F30), card text kept inside finished task rows (F27), one clock read in settle (F23), two slow reads (F3, F17), the band-floor check (F18), and two indexes for the health check (F36).
  - The nightly export's 100-second limit stays. T781 makes a failed or timed-out export raise an alert once a day; a longer limit is a separate choice when it starts to fire.
- The sentence in this file that said bounced emails "are now acted on" was wrong: T659 has not run yet. It is corrected above.

## Confirm link in the email: code by text only (D-5112, November 21)

- The Confirm link in a pick email now works in a browser that isn't signed in. It texts a code to that person's own phone, and the right code signs them in and opens the Confirm page.
- Still open: a person with no phone that gets texts can't use the link yet. The page tells them to link a phone in the portal. The email code the spec allows for them (SEC-004) is not built. Update (D-5315): T811 builds it.
- Still open: a person who marked "This inbox is shared" is asked for a code by the link, and then the Confirm page asks for its own code before the press. That second code step is not wired yet (the known gap from T261). Update (D-5313): T810 wires it; each press asks for its own code.
## Sign-in codes and phone approval (D-5117, November 21)

- T777 now fixes one thing: after a team member changes their phone number, the sign-in code is not texted to the new number until its text box is ticked. Until then the code goes to their email.
- It no longer also waits for your approval of the phone. Your approval decides whether a phone counts as the business's for texts and calls. A sign-in code goes to the member's own phone as their own second step, and an earlier decision's test expects that.
- If you want a member's phone to get no sign-in code until you approve it, say so. It is a small change, and members would get their codes by email until the approval page (T397) is live.

## Homeowner photo upload page is served (T674, D-5082, November 21)

- A signed-in homeowner can now add photos to her own request, see each one as businesses will, and send it or take it off. A photo she has not sent never goes on the card.
- Once her request summary has been shown to her, the photos can't change; the page says "Your request is past the photo step, so its photos can't change now." That line is new and short; change it if you want other words.
- There is no cap yet on how many photos one request can hold (the spec asks for up to 3 kinds of photo but sets no upload limit). Say so if you want one.
- When one request covers two kinds of work, a photo she sends for one never shows on the other's card, and pressing "Send this photo" twice counts once (D-5084).
- Nothing needs you now.
## Disputes with no evidence date (D-5164, November 21)

- A Stripe dispute that arrives without an evidence due date is now recorded and blocks refunds on that pick, with an alert naming the pick. Nothing is auto-submitted for it: you must counter or accept it in Stripe yourself. Its PRIV-007 retention hold counts from the day it was opened.

## "Link this phone" from the email now links the phone (T458, D-5173, D-5174, November 21)

- **What changed.** When a staff phone is blocked on a call, the email's "Link this phone" link can now link that phone for a signed-in owner or "Confirm and billing" team member. The owner's link works at once. A team member's link works only after the owner approves it, and the page says so.
- **Worth knowing.** The email that asks the owner to approve a phone a team member linked this way is sent since December 25, 2026, and names no digits of the phone, because we keep none (D-7657, at the end of this file). The owner can approve from that email or on the phones page of the business account. Also, no email carries the "Link this phone" link yet (recorded in D-3675).
- **Nothing needs you now.**
- A licensed-trade (ROC) business now gets a job card only while its latest license check reads Active and is under 72 hours old; every day the ROC list loads, each active business gets that day's check, so the "checked on" date on a quote card is current (D-5123, D-5124). If the ROC list and the live lookups both fail for 72 hours, ROC cards stop until one works again, as LIC-008 intends.
- If the state's ROC list can't be loaded, each licensed business whose last good check is going stale now gets one email after 24 hours saying so and naming when its job cards will pause; at 72 hours after its last good check the account is paused, and it resumes by itself, with no review, on the first list that shows the license Active. The pauses and resumes are counted in your weekly digest (T655, D-5184 to D-5186). Nothing needs you.

## Moves out of Arizona and rent-collection requests are now refused by text (T776, D-5081, D-5143, November 21)

- **What changed.** A text asking for movers to another state, or for home watch that includes collecting rent, finding tenants or leasing, now gets the "we don't cover" reply and no card goes to a business. This is checked when the trade is known and again before her card is shown or sent, so words added with EDIT are checked too. Moves inside Arizona and turnover cleaning "after the renters check out" go on as before.
- **The words that mean "this move leaves Arizona".** Phrases: out of state, another state, different state, out of Arizona, leaving Arizona, cross country, across the country, interstate, fuera del estado, otro estado, fuera de Arizona. Places: the full name of every other US state, Mexico, the Spanish state names Nueva York, Nueva Jersey, Nuevo or Nueva Hampshire, Carolina del Norte, Carolina del Sur, Dakota del Norte, Dakota del Sur, Pensilvania, Hawái, Luisiana, Misisipi, Misuri, Minesota (added after review; "Tejas" is left out because it also means roof tiles), and Needles, Laughlin, Vegas (so "Las Vegas" too), Henderson, Blythe, Palm Springs, Los Angeles, San Diego, Reno, Salt Lake City, Albuquerque, Denver. "California king" (a bed) does not count. Arizona towns never count.
- **New keywords with AI off.** Moving: movers, moving help, mudanza fuera, necesito mudanza, hacer una mudanza, ayuda con mudanza. Home watch: home watch, house check, house checks, cuidar la casa. Turnover cleaning: turnover clean, turnover cleaning, turnover cleaner, airbnb cleaning, vrbo cleaning.
- **Worth knowing.** A moving text that uses a state name another way ("by the Colorado River", "Washington Street") is refused too; she can text again without it. Tell us if a nearby town is missing from the list.
- **Nothing needs you now.**
## Fable's usage-limit fallback has a runner bug (D-5190, November 21)

- **What happened.** When Fable hit its usage limit, the runner was meant to re-run the task on Opus without counting an attempt. It did not record that switch, because its "was this a refusal?" check does not recognise a usage-limit (429) message (`runner/model_window.py` `REFUSAL`, used at `runner/cycle.py:3330` and `runner/__main__.py:493`). T615 lost a good attempt to it.
- **Now.** Once D-5189 (the switch off Fable, PR #1277) merges, no task runs on Fable and the bug cannot bite. T615 gets one more attempt after its flaky test is fixed (T789) and that switch has merged.
- **Before Fable is switched back on**, a harness task must make that check accept usage-limit and rate-limit text.

## T608: the arrow on "Get quotes" is not drawn (D-5209)

- **What.** The polish plan (D-4246) allows one arrow inside the home page's "Get quotes" button. A check in the site's own tests compares that button's code letter for letter, so adding the arrow would break it; the button stays as it was, without the arrow.
- **Your call.** If you want the arrow, a small task changes that one test line and adds it. Nothing else on the page depends on it.

## No AI-off launch; termite report moves to pest control (D-5214 to D-5216, November 21)

- **Your words:** "No AI-off launch" and "Move to pest control".
- **AI:** before you say 'go live' at Gate C you turn "AI on scrubbed text" on in the owner portal and run the phone rehearsal with it on. Gate C no longer accepts a written note launching without the AI writing calls; that work (T394) must be done.
- **Termite report:** "termite report for a sale or loan" becomes a pest-control job, only for a pest business that says it holds the wood-destroying category, and it stays free of the introduction fee. T790 makes the catalog and test change.
- **Keywords:** T716 adds 42 checked keyword phrases for when the AI is off.

## The termite report is now a pest-control job (T790, D-5223, November 21)

- "Termite report for a sale or loan" is now a pest-control job, sent only to a pest business that says it holds the wood-destroying category, and still free of the introduction fee. Home inspection keeps buyer, pre-listing and refinance inspections fee-free.
- New Spanish draft for a native speaker to check: the pest question's answer "Reporte de termitas para venta o préstamo" ("Termite report for a home sale or loan").
- A.R.S. 3-3633 (wood-destroying insect reports by a pest licensee) is still not independently verified.
## Outside code review 3 (D-5228 to D-5232, November 21)

- **Fixed by tasks:** a START racing an opt-out re-key now takes the number lock (T738); Confirm reminders follow the night hold and every business notice waits for each recipient's own time zone (T792); business notice emails no longer go out at night from the email queue (T793).
- **Sign-in link exception (D-5231):** the business-notice sign-in link keeps its code in the web address. It opens no session; it only offers a button that emails the same person a one-time 15-minute link, and the page tells browsers not to pass the address on. The privacy and security rules now name this as their one exception.
- **Spanish check (D-5232):** ChatGPT's blind back-translation of the 8 final Spanish texts matched all 8; the second AI's check (Grok) is still to do.

## Texting registration plan (Fable's decisions for you, D-5278 to D-5281, November 21)

- **Ask Twilio first.** The question to send is in `docs/handoff/Twilio_question.md` (now under Laftly, with the fee stated). Send it at the account checkpoint, after T800 to T805 land. For the registration, the page that shows our number is shown by a screenshot of how it will look at launch, since the number isn't public before Gate C. Register only after the written answer. If Twilio says this is third-party lead generation (error 30951), we don't register and we don't try toll-free: the service stays on web and email and it comes back to you.
- **One way to agree to texts.** A homeowner agrees by texting our number first. Once texting is live (after Gate C), the website chat just shows our number and the texting terms and asks her to text us; it no longer runs a request. If we ever run on web and email only, the chat works as it does today, but it never signs anyone up for texts.
- **No HELP reply after STOP.** Twilio blocks it. The SMS terms now send opted-out people to laftly.com/help and help@laftly.com.
- **Canada.** We now say texts work with US numbers; Canadian numbers aren't confirmed yet.
- **Not changed:** the STOP reply keeps its exact wording; a help link there would break its rule (only confirm).
- **Spanish check without Grok (D-5292):** each Spanish text that stays on is translated back to English twice by two fresh AI sessions that see only the Spanish (ChatGPT, plus a second model you have, or a second fresh ChatGPT chat). Done: both rounds (ChatGPT, then a fresh ChatGPT chat) matched all 8 texts. The style notes go to the paid review.
- **Two stuck tasks unblocked (D-5410, D-5411).** The security check that every form refuses unexpected fields found eleven owner and homeowner forms that don't; a small new task fixes them first (T827), and another adds the missing check that catches a secret added and then removed in the same push (T828). The business sign-up page may keep ignoring extra link tags beside `lang=es`, as the quote page does. A test helper that signed the owner in "in the future" is fixed by T829 so the phone-approval page (T397) can pass.
- **Key rotation gets two commands (D-5412).** The runbook (T117) kept failing review because rotating the vault keys had no command you could run. A new task (T830) adds `server rotate-keys` and `server retire-index-version`; the runbook then gives the full order, how to restore an export made before a rotation, how long to keep an old key's paper copy (30 days after the last export made with it), and to check opt-outs that arrived during a restore before un-pausing.
- **No arrow on the chat's "Send" button (T609, D-5342, D-4252).** The design allows one small arrow inside a main button. On the chat start screen the arrow made the automatic accessibility check unable to confirm the button's text contrast at phone, tablet and desktop widths, and an unconfirmed check fails the build, so "Send" has no arrow. The button looks and works like the others. Say if you want it tried again in a later design pass.
- **Home page texting number (T725, D-5347).** From Gate C, while homeowner texting is on, the home page shows the Laftly number in place of the "Get quotes" box: "Text Laftly at (number) to get quotes. That number is text-only.", then the texting consent line exactly as approved, linking to the texting terms and the privacy page. The Spanish home page shows the number with a draft Spanish consent line holding PARAR, for native-speaker review (`docs/copy/site-copy.md`, "Spanish home · texting consent line"). Before Gate C both pages are unchanged.
- **Quote-page update emails and key rotation (T729, D-5421).** The quote-page update address is sealed under `VAULT_KEY`, but the key rotation (`rotate_batch`) does not re-seal it yet, so an old key version must stay listed while such an address is held; a `vault.rs` place of its own and a rotation step are a later clean-up.
- **Owner emails carry the business footer (D-5526).** The weekly digest (T524), like the not-covered and HELP emails already sent to you, uses the shared account-email layout, whose footer is the business one with a manage link to the business portal. It works, but reads as if you were a business; an owner-specific footer would be a later small change. Say if you want it.
- D-5551: In web-and-email mode a business still gets its sign-up identity code by text when its public record has a mobile number. This is a Twilio Verify code, which needs no carrier registration, so sign-up works at launch; email and letter remain the fallbacks. Making email first in that mode (TXT-034) is parked until after the freeze. Risk: if Twilio Verify SMS itself fails, the business must choose 'That number is old' to get the email code. TD-TXT-15's email-or-letter identity clause is parked with it.
- D-5533: with email-only updates no text outbox row exists, so `last_quote_text` (`app/intake/src/quote_updates.rs:165`) loses TXT-017's clock and a later request may get no count updates; outside T730's files, for the post-freeze list.
- D-5554: Actions runner capacity is the build's limit (2-hour lane-job queue on Nov 22). A paid GitHub plan or larger runners would raise the concurrent-job cap; that is a purchase and Casey's decision alone. Lanes cut to 5 until T834, T835 and T836 land.
- D-5554: two further runner-capacity changes are deferred, not built, as high risk: the keeper's sleep of up to 340 minutes waiting for a hosted runner, and the gate's 15-minute merge poll. Each would need its own reviewed plan change.
- D-5617: words a short trade-naming first text leaves held under a request with no job (an adult who never sends a ZIP) are PRIV-008 job text, deleted by Delete my data now; a timed purge no later than 3 years after the first text is a follow-up task after the freeze (nothing can breach before November 2029); it has no task ID yet, and this line is its tracker. D-5533's Email-only gap is now T730's.
- D-5618: the business job page's "Change your quote" link opens the job page itself until a signed-in quote form exists; a business changes its quote from the card email's Quote link meanwhile. Done on December 25, 2026: the button now opens the quote form.
- D-5639: T839 (an under-13 purge also deletes her kept PROBLEM words and queues the Twilio body deletes at once) is a privacy freeze exception; new T840 carries the quote-update reader and gate changes for Email and web-and-email homeowners (split from T730, which keeps the update emails and needs a plan-fix requeue).
- D-5640 follow-ups, not built now: resend of a dropped or failed quote update at the same count (B1); MMS media outside picture texts survives Twilio body redaction (B4); the STOP-versus-send race in optout::send_checked, Twilio 21610 as backstop (B5); channel reset on email.suppressed (R3); a reply mid-send at purge time (R6); an alert when a queued provider delete finally fails (R9); the update email's unsubscribe link feeding the one suppression list (TXT-018), if T730 merges without it (U1). TXT-017's queue-time fallback (B3) is accepted as designed (D-4064).
- D-5646 follow-ups, not built now: the web-chat consent text and the chat page's "We'll answer by text" while homeowner texting is not live (the homeowner outbox path does not call may_text; T801 or a new task; CON-005, CON-021); the AI-018/AI-026 page wording when zero retention is signed and the AI switch is off; the task template's note that the files budget counts owned files only and docs/architecture.md is shared except sections 3 to 6.
- D-5657 follow-ups: T782 (in progress) was not re-checked by this pre-flight; T841 keeps hvac_repair with an R-39 fixture licence, or reports a plan gap, if a seedPick user asserts on the AC job text.
- D-5663 deferred: the baseline audit gate (one uncharged requeue when main's own dependency audit is red) is not added now; an outside pre-flight found the design needs structured per-SHA audit evidence on both heads, separate Rust/npm holds shared by claim and refill, explicit PR disarm/requeue/strike/resync rules, a bounded end-to-end deadline and a real advisory-remediation route (overseer security-fix PR); redesign as a harness task after phase 1. Until then the overseer requeues with --plan-fix after a main-wide advisory, as D-5638 did.
- D-5664 follow-up: T744's case B (a job closed before an auto-confirm charge has stored its PaymentIntent) is fixed in T689, not parked; a phase-2 money check, not traced end to end: the on-session Confirm press also passes `PickNow::Payable` (`press_of`, `app/portals/src/confirm_pay.rs`), so a press whose intent the page failed to open on load could meet the same window.
- D-5670 follow-ups: A11Y-030 is read strictly (error summary before the h1, GOV.UK pattern). T656/T657 fix the chat and five portal pages; 19 other portal templates still render the h1 first (focus and links already work); a later sweep moves them (phase-2 batch, no new task under the freeze). D-1612's open item gains one line: every opted-out text pick (picked or not) keeps the wrote-again follow-up until PICK-030's emails exist; once built they replace it on those branches. T734's home-page links show to every member (a non-owner who opens "Leave Laftly" is sent back to the home page, and a POST answers 403 storing nothing) and the pause-question link always shows (it answers 303 to the home unless the person may answer and the question is due), because the home view's files belong to T812, T813 and T668; owner-only and due-only links are a later polish. T518 counts only recorded Stripe calls as successes; a Stripe outage seen only by reads that leave no row is not alerted on.
- D-5581: held words of an adult who never sends a ZIP are PRIV-008 job text, deleted by Delete my data now and by a timed purge no later than 3 years after the first text; a jobless request has no close event to hook and nothing can breach before November 2029, so that timed purge is a follow-up task after the freeze and is not built here (D-5617). An under-13 stop purges them at once.
- D-5583: "Which fits best?" lists the catalog's English job type names in Spanish texts too; Spanish labels need a catalog field and the native-speaker review (TXT-003).
- D-5676: nine documentation tasks (T507 to T513, T551, T552) now run on Sonnet at medium effort and five more (T498, T514, T242, T612, T825) on Opus at medium effort; T499, the check that docs compaction loses nothing, stays at high effort; Opus still reviews every task. The two cleanup tasks T126 and T142 stay on Opus because they change payment, privacy and security code.
- D-5676 runner fixes queued for after phase 1 (the freeze): (1) a CI check cancelled for a timeout or by a newer push should not use up an attempt; (2) keep each attempt's failure reason in its history row, because `last_failure` is overwritten and at BLOCKED (`runner/cycle.py:485` to `:487`) only the previous attempt's text is kept.
- D-5676 follow-up: removing the old `create_refund` from the payments adapter and its about 60 test fakes is a later cleanup task that owns those files (no task ID yet under the freeze; this line is its tracker). T132 leaves the remaining forwarding code in place and only rewords the notes that said it would remove the method.
- D-5682 (your "Approved", Nov 23): new runner task T843 raises the pre-session smoke limit from 25 to 35 minutes, and after a plan or docs merge re-runs only the smoke's checks and Python tests plus two Rust tests instead of the whole 20-minute smoke. Follow-ups: (1) T843 marks a plan-half run in its `why` text because owning `runner/cycle.py` too would exceed the task's context limit; a later runner task that owns `cycle.py` (T395 is next) could record it as its own field. (2) T843 is not in kit/runner.json `claim_first`; if lanes keep idling on smoke, a plan change can put it first. (3) Check after T843 lands that the plan half's time on Actions is well under the full smoke's (not yet measured there).
- **Weekly digest and review flags (T524).** Each week you get one digest email with counts and job numbers only, and a link to the owner digest page; unopened for 4 days, it is re-sent once. The review flags (crowded trade, many NO or OTHER answers, lapsed picks, repeat requests with no pick) use settings you can change and never act on their own. "Unreadable business texts" shows as not counted until something records them. The email keeps the shared business footer (D-5526, D-5704).
- D-5715 (Fable's go on your "Ask Fable"): new harness task T846 hardens the J1 keyboard test that failed 2 of the last 60 Ally runs (the quote card a "Go back" link targets takes focus; the test checks it before tabbing). The cause is unproven (no failure in about 3,500 local trials). Known gap it touches, outside the task: after a failed package pick, the page at `?choose=N#quote-N` probably does not move focus to its error summary (A11Y-030), because the browser skips autofocus when the address names a card; a later fix for the pick-flow owner.
- D-5792 (overseer, freeze-allowed unblock): T305, which serves your scorecard, intake report and money pages, now also owns those three page templates so it can fix three accessibility checks (wide tables scroll inside their own labelled box; form labels, hints and boxes each on their own line; the month and date boxes become plain text boxes with the format hint they already show, because the browser date picker loses its keyboard focus ring). No wording or figures change.
- D-5793 (overseer, from your PF-Q1 ChatGPT job, every finding re-checked): T817 now catches a STOP phrase broken up by several invisible characters (for example "stop texting me" with hidden characters in two places), and a wider set of invisible characters; T843 re-checks, when it uses a shortened smoke run, that the full run it builds on is still fresh and unquestioned, and otherwise runs the whole smoke. Two of ChatGPT's findings were not real. T778, T799 and T749 were found ready. PF-T222 is filed for after the reset.
- Fable's scope decision (your "Have fable make the decision", Nov 24): T801 is built as about five tasks so web chat runs the whole request on the page with no texts (the spec requires it); T222 becomes J1 and J2 core journeys after a narrow test-clock fix, with variants last. Expect the finish to move from about Dec 7 to about Dec 10-14. Record: `docs/handoff/2026-11-24-fable-scope-T801-T222.md`.
- D-5809 (Fable, on your "Ask fable"): the end-to-end J3 test's step 5 fails now and then because a daily background check, run after the test moves the clock a day ahead, moves a freshly seeded test job on before its Confirm press. Not a product bug. New small test-fix task T847 seeds that job at the test clock and checks it is still waiting before the press; the attempts it cost T590 and T741 are given back afterwards.
- D-5810 (your option 3, cheaper models where safe): T612 now uses the cheaper Sonnet model (the build rules require Opus for application code in money, privacy, security and recovery areas, so most queued tasks must stay on Opus), still reviewed by Opus. Everything touching consent, money, privacy, texting, the 911 greeting, the runner and the audits stays on Opus. The T801 and T222 task chains planned Thursday will use Sonnet for test-only work.
- D-5836 (Fable decided, as you delegated): the full J1 and J2 end-to-end tests could never pass because the test website kept real time while the background worker ran on the test's fast-forwarded clock. Three Opus tasks fix that first (T848 and T854 keep signatures, rate limits, security logs and sign-ins on real time; T849 lets the test website use the test clock and keeps the session clean-up on real time), then a seeds task (T850). T222 becomes the J1 core test, new T851 the J2 core, and two late tasks (T852, T853) cover the variants. Known gaps: the "two AI readings disagree" part of J1 waits for the phase-2 AI wiring (T299), and in tests only the per-phone code limit and the daily call limits run on the test clock. Open item: the clock's own unit test needs a test-control feature run added to CI (a small harness follow-up, no task yet). Nothing changes in production. Estimated 160-300M tokens for this lane.
- D-5837 (overseer fix of a plan mistake): five Spanish refund texts were going to say "datos del cliente" ("customer data"), which our own wording rule forbids. They now say "dentro de 72 horas de recibir los datos del propietario"; same meaning, same message length. Still drafts for the Spanish reviewer.
- D-5848 (Fable decided, as you delegated): the web chat could never finish a request without texting her, because it was built to hand off to texts. It is rebuilt in ten steps so a request started in the chat runs fully on the page with zero texts: T856 (a request may be texted only after she texts in about that request), T857, T865, T864 and T858 (the chat asks every intake question on the page), T859 (photo upload on the page), T860 (the job card on the page), T801 (switches the live chat over and fixes the old tests), T861 (a small test fix for J1), and T862 plus T863 (the pick code goes by email when texting is off or in web-and-email mode, to an email she types in the chat; the chat asks for it once, after the cards go out). Known gap made honest: an older test (TD-INT-30) only partly proved the chat's question order; T858 and T533 now prove it fully. A test description (TD-CON-36) still described a text the rules already forbid, so its wording was corrected. Six planned database changes moved up one number. Nothing changes in production yet. Estimated 230-360M tokens; finish about Dec 14-18.
- D-5848 copy for the copy panel (draft, English and Spanish, T863): when texting is off, suspended, paused or in web-and-email mode and she has not typed an email yet, the chat's "cards sent" message adds one line asking her to type her email address in the chat so her pick code can be emailed to her. Also from Fable: a paused texting number is treated like a suspended one (the pick code goes by email), and the owner's help reply is texted only to a number that has texted us itself.
- D-5848 review round 1: the conversation email she types in the chat also appears in her "download my data" file. Copy for the copy panel (draft, English and Spanish, T864): if the chat lost her first message before the phone code, it asks her once to describe the job again.
- D-5848 update: the two background text checks (quote updates and job texts) move to T865 instead of T840, because T840 had already started.
- D-5864 (overseer fix of a plan gap): the site's backup font list now also names Liberation Sans, the font our test machines have, so the small-phone first-screen check passes when web fonts are blocked. No visible change for visitors.
- D-5848 pre-flight fixes: the live "text us" start screen is now its own step (T866) before T801, so each task stays within its size limit; several safety details were tightened (one consent record even when two first texts race; the pick code is checked the same way it was sent; the page says "email" when the code went by email).
- D-5876 (overseer fixes from outside review, verified): ten queued tasks get corrected instructions; the main ones: a webhook that keeps timing out now raises the vendor-error alert, the privacy leak test runs after the long journeys, and the "why did you pause" page passes the door test.
- D-5882 (overseer, from a verified Spanish copy review): five Spanish business texts now say "el propietario" consistently and say no more than the English (for example, the business sees only her first name, and a hold notice says we sent her no text, not no notice at all). Open copy item, not planned during the freeze: the Spanish help answers for closing a request and for cost say the owner "lo atiende de inmediato" (handles it immediately); they should say "lo recibe de inmediato" (gets it right away). That needs a code and test change, so it waits for a later task.
- Spanish copy is still a draft until the paid professional review (TXT-039).
- D-5888 (overseer, on your "Yes" of Nov 26 to a new money task): an outside money review found that when Stripe warns of fraud before her details are released, the business is refunded correctly but the homeowner's request gets stuck (it never goes back to her quotes and she is never offered her backup). New Opus task T867 fixes that, after T744. Two queued tasks get small additions: T796 also alerts you about a partly refunded second charge on a live pick, and T785 makes Stripe resend a dispute that arrives before the payment is recorded, instead of silently dropping it. The other findings were already planned or not real.
- D-5889 (overseer, on Fable's diagnosis): T820 (what goes in your data download) failed its third try only because one unrelated test sometimes finds "990" by chance inside a random security code on the page (about 1 run in 50). T820 is retried with no code change, and T811 makes that test check the exact stored price instead.
- D-5900 (Fable decided): as a trial to save tokens, T865 starts from a checked draft written by an outside reviewer (`docs/handoff/drafts/T865.md`); its instructions also get corrected line references, and one file that sends no texts is dropped from it. We will compare T865's cost with similar tasks.
- D-5901 (Fable decided, on your "most efficient without degrading quality"): every build session now checks, before handing in, that each new test would actually fail on a near-miss wrong input, so fewer tasks need a second review round. New small task T868 makes two tests that could fail by pure chance (about 1 run in 200 for one of them) exact instead; nothing in the product changes.
- D-5907 (overseer, on your "Do what you think is best"): from a checked outside compliance review, T822 now also (1) makes the handyman promise say the job is casual or minor work and not one part of a bigger job split up to stay under $1,000 (the no-split promise you were told about was not actually written anywhere), (2) fixes a privacy-policy sentence that said our server finds and blurs faces and plates (it doesn't yet; that starts with the AI photo screening), and (3) adds an English translation of the Spanish sample text to the texting registration.
- D-5907 open item, before homeowner texting goes live (Gate C), not phase 1: a new FCC rule (26-67, in effect since Nov 25, 2026) says a person can stop texts in any reasonable words, not just STOP. Today the app only understands a fixed list of words and phrases. The plan is a wider phrase list plus a "possible opt-out" hold: automated texts to that person stop and the message goes to you, with an alert if it isn't handled within 10 business days. Fable: Gate C blocker, planned in the phase-2 plan PR (two tiers: wider CON-010 list; a possible-revocation hold that auto-converts to an opt-out at 5 business days).
- CCPA: decided not applicable at launch (Fable, D-5907). Recheck at Gate C and each January: thresholds, any California nexus, any revenue that is not a homeowner-directed introduction, and California's breach-notice deadline.
- D-5918 (Fable, on your "make this as efficient as possible"): three fixes to stop wasted attempts. T856 (on the critical path) gets the one file it was missing and is retried. A new small task T869 fixes the scanner so a task's unfinished work can be saved and continued (no save has ever worked, because the scanner mistook the standard "Co-Authored-By" line for a personal email). The five long end-to-end journey tasks start on the stronger Opus model, since every recent first try on the cheaper model failed.
- D-5954 (Fable decided): T657 (form errors point at the right field) failed its third try only because of the same chance "990" test that tripped T820 (D-5889). T657 now waits for T811, which makes that test exact, and is then retried with no code change.
- D-5955 (Fable decided): T849 (the test server uses the test clock for business time) kept failing because one homeowner journey moves the test clock forward while other tests still need their short-lived links. T849 moves that journey to the group that runs last, as the rule already says; no test is weakened. T849 becomes a test-harness task so it may change that shared test setting, and the privacy sentinel task T120 now runs after it.
- D-5971 (Fable decided, on your delegation and "near-perfect efficiency"): two tasks were too big for one session to take on, so the build had stopped picking them up. The consent task T856 drops one file it never needed to change; the email-code task T811 is split in two (new T871 builds the email sending, T811 then wires it into the Confirm link and fixes the chance "990" test). Every build session is now told to stop at once and report when the clean fix needs a file it doesn't own, and to stop and report after two failed fix rounds on the same check instead of burning the attempt. The overseer also checks every waiting task's size on each wake, and a cheap pre-check looks two steps ahead for missing files.
- D-5972 (Fable decided): two stuck tasks get the file they were missing. T734 (a business can leave) may add the one stylesheet line its leave page needs so its answer buttons pass the contrast check. T862 (the email she types in her chat) keeps the privacy work; a new task T870 puts that email in her "Download my data" file (with her requests, no new section), read only for her own signed-in session; a test proves one homeowner's session can never read another's.
- D-5978 (Fable decided): T849 (the test server uses the test clock) kept failing one step of the business journey because the test's fake licence check was dated by the database's real clock while the app reads the test clock, so after the journey jumps a day the licence looked stale. T849 may now date that fake check by the test clock; no test is weakened and no product code changes. It gets one more try on its kept work, first checking that the licence check really is what ended the pick.
- D-5979 (Fable decided; a cheap pre-check found these, a stronger model confirmed each, as D-5971 set up; no scope change): three problems fixed before the tasks start. T746 is told not to change a shared page structure that other finished tests build, so it can't break them. The two full-journey tasks T222 and T851 write their steps so the keyboard-only check T532 can reuse them instead of copying them. Three intake tasks that were too big for one session (T723, T718, T719) drop files they only need a line or two of, so the build can pick them up; nothing they must do changes.
- D-5980 (Casey's own call): the build now runs one task at a time instead of five. After each task, its token use is checked and a one-line note goes in `docs/handoff/efficiency-log.md` with anything that can be done better next time. Work will move more slowly by the clock, but most of what is left is one chain that has to run in order anyway.
- D-5981 (your go: "Yes and do that before moving on"; Fable designed it): a trial on the next three tasks (T871, T857, T865). Opus writes a short plan for each (about 0.14M and 0.22M tokens for the two new ones; T865 already had one), the cheaper Sonnet model does the work, and Opus still reviews every change, privacy and consent included. A failed try goes straight back to Opus. It counts as a success if at least two of the three pass on the first try and Opus tokens drop by at least 40% against similar past tasks; it is undone if two fail first try or a privacy or consent mistake gets past one review and is sent back twice. Results go in the efficiency log.
- D-5982 (Fable decided; caught by an Opus re-check before the next task starts): the written plans for T857 and T865 were matched to the consent code T856 actually built, which caught one plan instruction that would not have compiled. Fable also decided a child-safety point: if the "you must be 18" text to a young person can't be sent (no texting consent), the request is still closed and an under-13 child's data is still deleted; only the text is skipped. A small new task, T872, makes that change before T857 starts, so T857 stays small enough for the cheaper-model trial.
- D-5988 (your ask: "send you a short update every 10 minutes"): while a task runs, the build session now writes one short line about every 10 minutes (what step it is on, what's done, what's next, test counts) next to the task in the build's status record; the last six are kept. Phone- or email-looking text is blanked out before it is saved. It costs about a dozen tiny extra steps per two-hour session.
- D-5989 (Fable decided, on your delegation; an outside check of the web-chat tasks, confirmed by Opus): four small new tasks (T873 to T876) build the missing pieces first, so the web chat can run a whole request on the page. Fable's five calls: (1) a gas or danger warning shown on the page counts as the warning, and the request stays on hold until she says SAFE, with every page reply repeating the warning; (2) LIST on the page points her to her private quote page; (3) for web-only requests the "cards are out" message says "We'll email you when the first quote comes in" if we have her email, otherwise "Your quotes will show on your quote page" with the link; (4) that message is saved and shown the next time she uses the page, and emailed too if she has an email; (5) opening the chat again in a new browser joins her existing web request, but if her request is already running by text, the page just tells her so and points to help. Open question for you: the web chat never asks for an email, so a web-only homeowner who closes her browser may have no way back to her quote page.
- D-5995 (your answers: "Email or phone number and have option for both", plus (a), (b) and (c)): the web chat now asks once, right after her name and address, how she wants quote updates: Email, Text, Both, or SKIP (quote page only). Email saves her address and the first email has a one-tap confirm link; that address can also get her pick code. Text never texts a number typed on the page: it tells her to text Laftly from her phone, and that text is her OK (or says texts aren't available yet). Both does both, with texts starting once she has texted in. Text-first homeowners are never asked. Two new tasks (T877, T878) build it; the cards-out email task T876 now sends to that address.
- D-5996 (your "Yes" to making sure tasks pass beforehand): before each task starts, Opus writes and checks a step-by-step plan against the current code, the tests it touches are run many times to catch chance failures first, and the plan lists the test-coverage minimums it must keep. A new small task (T879) adds the "run these tests many times" button. About 0.3M tokens a task; the plans are dropped if they stop saving tokens. The first check already found and fixed a missing permission in T862.
- D-5997 (Fable decided, on your delegation; an outside review of the web-chat tasks, checked by Opus): (1) after her name and address, the web chat shows her request card first and asks how she wants quote updates in the same reply, so walking away at that question never stops her request; any answer it doesn't understand just moves on. (2) A gas or danger warning in the web chat is shown on screen only, not also emailed: at that point we almost never have her email, and the warning leads every reply on her screen until she says she is safe. (3) The SKIP wording is now "You can see your quotes on your quote page either way." (4) A web-only homeowner with no email can still pick: the pick page offers "Call me with the code instead", a voice call to her own phone, and never asks for an email there. (5) "We never share it with businesses" stays; only the rule's wording was tightened. The rest are build-plan fixes across T858 to T878.
- D-5998 (Fable decided): T849's journey test ran out of its hourly allowance of code texts from the test machine, because every earlier test had already used it in the same hour. Before that step the test now clears only its own hourly counters; the limit, the product and every check stay the same. T849 gets one more try; attempt 5's finished fix was never saved to GitHub when it stopped, so attempt 6 redoes it first. Note for later: the runner should save a task's branch to GitHub whenever an attempt stops on a plan gap; that is a runner (harness) change for a later task, not made here.
- D-6020 (1) (your "Yes do it all"): tasks that touch shared test setup (clocks, test projects, rate limits, shared seeds) now run the whole browser test suite right after their first main change, not only at the end, so a plan problem shows up early instead of after hours of polishing. T849's next try does this.
- D-6020 (2): if one task gets stuck on a plan problem a second time, it is split into smaller tasks (Fable decides the split) instead of being retried a third time.
- D-6020 (3): two new small runner tasks (T881, T882), first in line after the task now running: when a try stops or gets blocked, its unfinished work is saved to GitHub (scanned for secrets and personal data first, as today) and the next try continues from it, so work like T849's lost fix is never thrown away.
- D-6020 (4): a new task (T883) adds a short checklist for any change to the build's workflows or scripts (never hide a tool's failure, as happened in T879's first try) and a size cap on task instructions (5,500 characters), so later plan changes point to earlier decisions by number instead of repeating them.
- D-6020 (5): T849's instructions were trimmed so the new step fits; three other large tasks (T785, T823, T801) could not be trimmed below the 43% target by wording alone, because most of their size is the files they must read; they stay under their limits.
- D-6020 (note): `BUILD_BRIEF.md` Appendix A (the old scheduled-task prompt) is locked, so T883's workflow checklist is not added there; no session has used that route recently. If you ever start runs from it again, it needs the same sentence in a plan change.
- D-6021 (1) (your "Ok make it all happen"): before a task starts, the overseer checks whether it is too big (more than 10 files, or an estimate over about 5 million tokens) and Fable decides whether to split it first. Of the next 10 tasks, only T849 is that big; nothing was split yet.
- D-6021 (2): every task that touches shared test setup now gets an outside ChatGPT check before it starts; Opus verifies each point and Fable decides.
- D-6021 (3): when a try fails in a way that looks like bad luck, the overseer first reruns that test many times with T879's button before retrying or changing the plan.
- D-6021 (4): a new small runner task (T884) has the runner, not the builder, run the long smoke test at the start and at hand-in, so builders stop spending turns waiting on it.
- D-6021 (5) (Fable decided): a new small runner task (T886) lets the reviewer fix a tiny wording-only problem itself (at most 10 lines of notes or comments, never code or tests) instead of failing the whole try. T857's first try failed on exactly that: one word in a note.
- D-6021 (6): T857's second try only changes that one word ("contact" to "request"); its code and tests already passed review.
- D-6021 (7): T881's first try hit a gap in its own instructions: it needed to change the file that lists the allowed kinds of saved work, but it wasn't allowed to touch that file. It may now. The same check found two smaller gaps in T884 and T886, fixed before they start.
- D-6028 (1) (your approval; Fable decided): each try now has a fixed size limit for the builder, measured by the runner: at 8 million tokens or 80 turns it wraps up, and at 12 million or 110 it saves its work and stops. Nothing is thrown away: the task waits, Fable decides, and the next try continues from the saved work (new tasks T887 and T889). Your 150-turn / 30-million flag stays, and no job is cancelled without you.
- D-6028 (2): when a change touches the app, the runner itself runs the browser and accessibility test suites at hand-in, with one chance to fix a red result in the same try, instead of finding out in CI afterwards (new task T888). The three biggest wasted tries this week all failed exactly there.
- D-6022 (1) (your "Ok make it all happen"): the big design document (`docs/architecture.md`, 327 KB) is now a short index plus 23 smaller files by topic and crate, moved word for word with nothing changed or dropped. Each task now reads only the parts it needs: the typical task's reading load fell from 28% to 20% of its working space, and no task's went up.
- D-6022 (2): a new small task (T885) lets builders write straight into those smaller files. Until then they add new notes to the index, and the next plan change files them in the right place.
- D-6022 (note): this change goes in right after D-6021 and does not wait for T857 or T849; if either one's saved work touches the old document, it puts its note in the index as written.
- D-6034 (Fable decided): T849 (the test server uses the test clock), which has used about 51 million tokens over five tries, is split in three. A small new task (T890) first makes the three test-journey fixes found so far, which are safe on today's server; T849 then does only its server changes, continuing its saved work; and a new last task (T891) checks that a business confirming 100 test days later is charged and sees the charge on this month's statement, a check T849's own test never really made. T891 must finish before the account checkpoint, so it cannot be forgotten. No test is weakened.
- D-6035 (Fable decided): an outside check of the next harness tasks (keeping a stopped try's work, the hand-in smoke, the reviewer's small doc fix, the per-try size limit) found six spots where the instructions would have tripped the builder; each was checked against the code and fixed in the task text before anyone starts it. No test is weakened.
- D-6036 (Fable decided): the same check on the next eight chat tasks fixed their instructions before they start: the first one now builds one shared piece that the later ones reuse, a safety word in her earlier chat lines stops everything at once, and the privacy task T862 now runs right after the T849 work so its database change lands first. No test is weakened.
- D-6037 (Fable decided): the same check on the next six chat tasks fixed their instructions before they start: two tasks now also list their new homeowner messages where a text-scan test needs them, a second job in one request gets its own photo steps, the no-reply wait copies the proven job wait, and the update-choice task is split in two (the storage first, then the questions and their words) so each fits one session. No test is weakened.
- D-6038 (Fable decided): an outside review of two finished consent tasks found that the web chat's ZIP step could save an address before checking the chat session (not yet reachable, since nothing calls it yet); a new task fixes that before the task that will call it, and two small later tasks make job texts find their request one strict way (one deliberate change: a second job in the same request now gets its close, check-in and feedback texts after the request closes, as the first job already does, still only with her own texting consent and never after she opts out) and refuse a text addressed to anyone but that request's homeowner, both before the account checkpoint. No test is weakened.
- D-6039 (Fable decided): an outside check of the new and next tasks fixed their instructions before they start: the test-journey fix now makes its two changes together before its first full run, the clock task's earlier work no longer trips its size limit, the statement check uses the real server setup, the web ZIP check also locks the request and checks it is her own, one impossible test setup is replaced, and the update-choice tasks name their states and limits exactly. No test is weakened.
- D-6040 (Fable decided): an outside review of the payment code found two rare ways a pick that had just ended could still be charged without the system ending it itself (a refund still came, but only by a backstop), two timing gaps when a charge starts, and a timing gap when a card-fix window ends; three planned tasks now close them before Gate C, one new (T896), each with a test that fails first. Two notes, no change: the monthly fee limit counts a charge in the month it was started, while the statement lists it when it was booked, so a charge started at 11:59 p.m. on October 31 and booked at 12:01 a.m. on November 1 counts toward October's limit but shows on November's statement; and an ended pick's payment is ended in Laftly, not cancelled at Stripe (a late success is refunded), so a Stripe-side cancel could be added later as extra hardening. No test is weakened.
- D-6041 (Fable decided, on your "Ask fable and make it happen"): Sonnet is now the default worker for small build tasks that do not write money, privacy, security or recovery code (8 queued tasks switched); 54 stay on Opus because the build brief requires it (53 sensitive-code tasks and one that changes two parts of the app), Opus still reviews every task, any retry runs on Opus, and every worker is told to reuse existing money, privacy and consent helpers and say which. If fewer than 6 of the next 10 Sonnet tasks pass first try, or a Sonnet defect in money, privacy or consent code reaches main, it goes back to Opus. A new small runner task (T897) stops a quietly made commit from costing a whole attempt.
- D-6047 (Fable decided): an outside review of the under-18 stop found that common ways a child gives her age ("I'm only 12", "I'm twelve", "I'm in 6th grade", "estoy en la secundaria") were missed, that "I'm 15 years older than my wife" wrongly stopped an adult, that a stop could skip deleting a child's data when the request had already closed, that a held job card could still go out after the stop, and that the website chat could still take a child's phone number after she gave her age. Four new tasks (T898 to T901) close these before Gate C, each with a test that fails first; an older task (T818) is dropped because its work is already done. One thing to know: if a child texts from a parent's phone, the stop deletes the requests on that number, the parent's included; we can't tell them apart, and the rule has no exception, so this was accepted. No test is weakened.
- D-6062 (Fable decided): an outside check of the two age-stop tasks before they start found that the privacy filter could remove a child's stated age as if it were a name ("I'm fifteen" became "I'm [removed]"), so the age stop never saw it; a new task fixes that first, the age rules got their missing forms, and the stop's lock-race fixes moved to a task of their own. Two things to know: when a 13-to-17-year-old is stopped, any of her jobs on her other requests already at Payment pending or Connected (a business picked, paid or free) is left alone (a job on the request she was stopped on is cancelled, as today): nothing is deleted and the spec sets no refund for it. Under 13, those jobs are cancelled by T680, the usual cancel-refund rule refunding a paid pick, and T680 must finish before Gate C; until then, an under-13 stop leaves such a job, a free pick's included, un-cancelled. One accepted residual: a bare "Ya estoy en la primaria." ("I'm at the elementary school now.") from an adult, such as a parent at pick-up, still reads as an under-13 stop and purges, since the words cannot be told apart. Another: an adult's unitless pair of numbers ("I'm like 5, 10 away") still stops, the cost of keeping "I'm 12, 13 in March" a stop.
- D-6068 (decided by Claude, no change to the product): a test of the help email could fail by pure chance, about 1 run in 200, because the email carries a link with a random ID that sometimes contains "555" or "0142", which the test reads as a leaked phone number; it cost T884 a failed attempt. New small task T907 makes the test skip only that random ID and check every other word exactly as strictly as before; nothing in the product changes.
- D-6074 (Fable decided, on your "Fable decides"): a check that fails by pure chance, in a test the task never touched, will be run once more before the task loses an attempt (T884 lost one this way, and its second try cost 2.75M tokens for the same work); a new runner task, T908, builds it, and each such re-run still tells us so the flaky test gets fixed first. Two other asks are not built because they already work: the smoke skip exists (tonight's full smokes ran because the last green one was over 6 hours old), and no keeper wake was missed. One open problem for a later task: the saved smoke build is about twice its size limit, so every smoke builds from scratch and the disk can fill.
- D-6075 (Fable decided, on your "Fable decides"): the saved smoke build was about twice its size limit (54 GB against 24 GiB), so it was never saved and every runner job spent 30 to 50 minutes rebuilding and re-running it; a new runner task, T909, turns off the debug information that made up most of each test program (measured: 81 MB to 27 MB, 104 MB to 42 MB), which should bring the build to about 21 GB so it is saved and reused. Panic messages still show file and line. If a test or coverage check goes red because of it, only those two settings are undone.
- D-6086 (Fable ruled on two points; the rest is Opus-checked): two queued tasks were tightened before they start. T908 (re-run a chance failure once) now re-runs only a clear single Rust test failure outside the task's own files, and its "re-run happened" message is saved at once rather than lost; any other kind of failure fails as today. T824 (the "Close which?" time limit) also makes the website chat's close step check the chat session first, so the wrong chat session can change nothing about her close (an outside consent review found the gap; nothing is live yet, since no page calls it).
- D-6087 (Fable decided): a second outside check of the four age-stop tasks, before the first starts, found more ways a child's age could slip past the stop ("tengo 12 años de edad", "I'm 12 please help", "I'm turning 13", "I'm attending middle school") and two ways an adult was wrongly stopped ("I go to elementary school to pick up my son", "I'm 1 year older than my wife", which stops an adult on today's code); each is fixed in the plan with a test. If the stop races another change to one of her jobs and keeps losing, the stop still happens and you get one alert, "intake.age_stop_job_open", pushed to you at once (and listed in the owner portal), to cancel that job by hand. Two things we accept on purpose: If a homeowner's saved name is itself an age or school word (Im, My, Junior, Minor, Chico, Nina and about 30 more), the privacy filter no longer removes that word from the text the AI reads, so a child's stated age on a parent's phone is never hidden from the age stop; only that one common word of the name is exposed, never a full name. An adult who quotes a child's age in the first person ("my son said, 'I'm 12'") is stopped as if under 13 and that request's data is deleted; we accept this on purpose, because any rule that skips quotes would also skip a child quoting herself, and the adult can simply text again. Age stop: an adult who writes 'I attend middle school for the games' or 'I go to high school to get my son' gets the 18-or-older reply (accepted false stop, so that no child is missed); only 'to pick…' and 'to drop…' pass (D-6087). Also accepted: a bare number right after a removed name with no 'years' ('I'm Zelda twelve') gives no stop (D-6087).
- D-6089 (Fable ruled on six points; the rest is Opus-checked): an outside check of the next runner tasks and of T884 tightened five queued tasks and added one. New T910 fixes a hole T884 exposed: the runner's own test run let most real failures through (only one exit code counted as red), so a broken change cost a whole attempt instead of one quick fix round; now every real failure counts, a hand-in waits when main can't be read, and the pre-hand-in check runs without the job's tokens. Before Gate C (Fable's choice, recorded, to be planned later as two tasks because one would be too big): the session and its helper agents will hold neither the push token nor the job token; the session only records the approved head, and a later step, the only one with the push token, runs main's runner code, checks that head is the reviewed one, and pushes it. If T886's current attempt fails, its doc-fix rule narrows to Markdown files only.
- D-6090 (Fable decided): a second outside check of the age-stop tasks found that the privacy filter could still erase a child's age when it took it for part of an address or a gate code ("I'm 12. Elm St" became "I'm [removed]"); a new task, T911, makes the address and code filters stop at the end of a sentence and never take "I'm 12" or "tengo 12 años", while real addresses and codes are still removed. The age rules gained more ways children say their age ("I'm actually 12", "I'm 12 rn", "I'm going to be 13", "I am not even 13 yet", "estoy en 5º grado"), and the school rules became their own task, T912. Accepted on purpose: if a saved name is one of about 40 more short words the age check reads ("Am", "Este", "Younger" and the like), that one word is no longer removed from the text the AI reads; "I'm 12, 13, 14, 15" gives no stop (the filter removes it as a phone-shaped number); an adult who writes "Estoy en la secundaria, soy maestra" gets the 13-to-17 reply (nothing is deleted); and "I am in elementary school parking lot" from an adult gets the under-13 stop and its data is deleted, so that no child is missed. Also accepted as rare false stops, since the adult can simply text again: "I'm 10 years a homeowner", "I'm 15 years my wife's senior" and "I turned 2 and it broke" (D-6090).
- D-6091 (Fable ruled; the rest is Opus-checked): the reviewer's small doc fix (T886) failed three times because telling a code comment apart from code in every file type kept finding new tricky cases, so it now covers Markdown files only; any change to a code file, comments included, goes through the normal fix round. Four web-chat and privacy tasks were also tightened: an email address in quotation marks or in a forwarded line is never kept as hers (T862), a repeated web-chat message re-shows the current question and stores nothing (T858), the words she typed before the code are replayed only inside the same safe step so a failure leaves nothing behind (T864), and the website close step refuses a chat with no open request (T824).
- D-6094 (overseer): a security notice published today about a math library (curve25519-dalek) turned the build's dependency check red. The bug is in a kind of calculation our encryption library never does (and the live build doesn't even include the affected part), so the notice is ignored with that proof and a review date of Jan 31, 2027; it comes out when the encryption library we use moves to the fixed version.
- D-6102 (Fable decided): a third outside check of the six age-stop tasks found more ways a child's age could slip past ("Thanks, I'm 11", "I'm lowkey 12", "soy niña de 11 años", "I'm a 5th grader", "estoy en la primaria y necesito ayuda", "I'm 12. 928 555 0134 is my mom's phone") and ways an adult could be wrongly stopped and have data deleted ("I'm 12 years and 3 months into this remodel", "tengo 5 años acá", "I'm 5' and can't reach the smoke detector", "Estoy en segundo, el baño de arriba gotea"); each is fixed in the plan with a test, and real addresses and gate codes are still removed. Accepted on purpose: "estoy en kinder" gives no stop; if a saved name is one of the short words the age check reads (now also "Miles", "Will", "Next" and the like), that one word is no longer removed from the text the AI reads; "I'm 7" followed by a removed name word, "Soy cliente de 10 años" or "I'm 10 u there?", can wrongly stop an adult (rare; the adult can text again); misspelled numbers like "twelf" give no stop.
- D-6101 (Fable ruled on eight points; the rest is Opus-checked): two outside checks tightened fifteen queued tasks before they start. The web chat's "How soon?" re-ask now uses the same decision as texts, so the two can't drift apart; a repeated web-chat message re-shows the question and changes nothing. On the runner side: a stuck "re-run happened" note now times out after 10 minutes instead of holding a task forever, the runner waits up to about 3.5 minutes (not 15 seconds) when it can't read main before giving up on a hand-in, a worker that hit its token budget never gets another fix round, and an over-budget note gets a unique name so it can't get stuck. One small risk is accepted and logged: if main stays unreadable that long, the attempt's finished work is still lost.
- D-6103 (Fable ruled on seven points; the rest is Opus-checked): an outside check of the next four runner tasks and an outside review of T910 found gaps; T910's tests missed five deliberate breakages. A new small task, T913, closes those test gaps, makes the runner wait a little over a minute (10, 20 and 40 seconds) when it can't read main at hand-in, stops a slow read from hanging the hand-in (each read gives up after 30 seconds, so the whole hand-in still fits its 10-minute call), and keeps the AI login token away from the test children; it goes before T888 and T908. The budget task now keeps a stop once it has been seen even if the session crashes, and raising a task's turn cap never brings its wrap-up earlier. Small risks accepted and logged: a smoke result that can't be saved is let through (the merge checks still catch a red), and a login file on disk is still readable by the test children.
- D-6104 (Fable decided, under your ask for speed and fewer tokens): the tasks that save the most tokens and time go first, then the child-safety and product tasks; the small merge-wait improvement (T902, saving at most 15 minutes and only sometimes) moves to the very end. Outside reviews now run only for child-safety, privacy, money, licensing and consent tasks or big ones; drafts are kept only if they cut turns by a fifth after 10 tries; a task that fails twice gets re-scoped. Still one lane: tokens, not lanes, are the limit. Plan changes keep merging only while a task is running, because a merge at claim time cancelled the next job and cost 2 hours on Nov 29.
- D-6115 (Fable ruled on five efficiency points; you said "Yes"): two small test-only runner tasks (T880, T761) now use the cheaper Sonnet model to write, with Opus still checking the work. A new small task, T914, lets a finished task's follow-up run save the build cache (so the next job doesn't rebuild from scratch, about 10 minutes each) and puts a 5-minute limit on each test program in the smoke check, retried once only if it ran out of time, never if it failed; a hung test now costs at most about 10 minutes instead of 35. Very small tasks may now be merged into one when they're alike (none qualify today). Starting the next job's setup during the merge wait is put off until we have ten tasks of timing data. Twelve tasks were also pointed at their prepared drafts.
- D-6117 (Fable ruled; an outside draft review, Opus-checked): before three queued tasks start, their plans were tightened. The business's Quote page will really show the homeowner's answers (it uses a different page path than planned, so the task now covers it and waits for T657, which edits the same page; if T657 keeps failing, that page moves to its own task). An emergency job's card-fix clock is set correctly however the Confirm page is first opened, answers use the right trade's wording, and two runner and payment tests are made stricter. Two small leftover risks are logged, not built.
- D-6144 (Fable ruled; you said "Yes, two lanes"): your weekly usage meter showed each task costs only about 0.4% of the week, and most of yesterday's spend was the overseer's own checking, not building. The build goes back to two tasks at a time, with a stop rule that drops to one if usage runs ahead of a straight line to 92% at Thursday's reset. The overseer's own spend is capped at about 1.5% a day.
- D-6145: ChatGPT's drafts for three upcoming tasks are wired in. Its one real catch: an emergency-text test set up a homeowner without the consent record that real texts create, so a planned consent check would have failed it. That task may now fix the test's setup only, with every check in it unchanged.
- D-6165: two small set-up tasks unblock the full homeowner and business journey tests: T915 lets the test texting service send a real fake photo, and T916 makes business sign-up save the Google and Yelp links. Both test-only shortcuts are impossible to turn on in a release build.
- D-6166 (Fable ruled): an outside review of the message scrubber, checked by running the real code, found that this morning's age-protection change lets some phone and address digits reach the AI, and that a few age phrasings after a Spanish street word are still wiped out. New task T917 fixes both, in parallel with T898. Known small gaps left for later: "I'm at 12 Sample" (a two-digit house number with no street word) and a full name ending in an age word, such as "Zorvane Twelve".
- D-6173 and D-6175 (Fable ruled on ChatGPT's token study): the second review after a fix now reads only what changed plus every file the fix touched. A follow-up task keeps full re-reviews for safety, privacy and money work. A trial runs ordinary build tasks at medium effort. The all-in cost per task, overseer included, is about 1.1% of the week, so not all 60 remaining stage-5 tasks fit before Thursday's reset; the build drops to one lane if usage runs 2 points ahead of plan.
- D-6174: ChatGPT's draft for the scrubber fix (T917) found three contradictions in the task's own wording, including one that would have forced changing an existing test; all three are fixed before T917 starts.
- D-6186 (Fable ruled): ChatGPT's review of the age stop found 43 real defects, checked by running the real code. Four crash on ordinary cut-off sentences, some purge an adult and some miss a child. Two fix tasks now come before the school-age task: T918 fixes the crashes and missed children, and T919 fixes the false purges. When a sentence could mean either, the stop wins.
- D-6187 to D-6189: ChatGPT's drafts for T852, T853 and T866 are wired in. One real gap: the test harness has no fake business number, so T920 adds one. T921 keeps full second reviews for safety, privacy and money work. The context-trim task and the effort trial aren't worth building yet.
- D-6190 (Fable ruled): ChatGPT found where failed attempts come from: wrong plans, outside test failures and review findings. No new build tasks; the ChatGPT pre-claim drafts now also list every file a task must change, and the overseer checks main's security audit before each wave.
- D-6193 (your "Yes"): three lanes, to finish stage 5 by Thursday's reset. Today's tasks cost about 0.5% of the week each, so the budget covers what's left; two lanes were too slow. The build drops back to two lanes if usage runs 2 points ahead of plan.
- D-6192 (Fable ruled): ChatGPT's texting-rules review. Quiet hours are right (499 of 499 checks). Two real problems confirmed so far, including an opt-out a hidden character can slip past. Two fix tasks (T922, T923) test every finding first and fix what fails; both must be done before Gate C.
- D-6194 (Fable ruled): ChatGPT's review of how homeowner contact details reach businesses. Three fix tasks: T924 stops a phone number typed into the address answer from reaching the business, T925 tests and fixes timing gaps around cancel, dispute and close, and T926 fixes a name the scrubber can miss and ties photo links to their viewer. A bigger rework (one contact copy per job) waits for a ChatGPT draft and must be done before the first live charge; until then the known shared-email gap is accepted only because no real data exists.
- D-6225 (Fable ruled): ChatGPT's money and calls/notices reviews. Seven fix tasks (T927 to T933), quote-edit locking first. A saved card now counts toward "one free first win per business", so one card can't win free twice under two names; a business with no card still gets its free win by pressing Confirm, checked by its license, city listing, contact and owner name. Two findings accepted as they are: a faked caller ID on a linked phone with one open job still connects without a PIN, as designed, and a job closing in the same instant a call comes in still connects that one call.
- D-6225 Gate C question for Casey: should a business have to save a card (no charge) before its free first win, so the card check always applies? Today it doesn't; a match found later is flagged for your review, never charged automatically.

- **Gate C blocker (D-6246, CR-PORTALS P03):** a code sent for one purpose (sign-in, copy, delete or Confirm) may satisfy another purpose's check if Twilio Verify reuses or replaces the pending code for the same phone. T939 fixes it after T131 records Verify's real behaviour in the sandbox. Nothing for you to do now.
- **For the native-speaker review: three draft Spanish sign-up messages (D-6312, T916).** A Google or Yelp link refused on the Spanish sign-up form now shows one of: "Pegue el enlace de su perfil de negocio de Google, el que le da su botón Compartir. Debe empezar con https:// e ir a g.page, maps.app.goo.gl, share.google, g.co/kgs o google.com/maps, sin ningún número de teléfono."; "Pegue el enlace de la página de su negocio en Yelp. Debe empezar con https://www.yelp.com/biz/ y no tener ningún número de teléfono."; "No pudimos abrir esa página. Revise el enlace o déjelo en blanco." Nothing for you to do now.
- D-6304 (Fable ruled): outside reviews of quotes, picks, licensing and data retention were run as tests on main. Real defects to fix before the first live charge (stage 6, planned next): a pick never runs the live licence check; a paused pest licence can still quote and be charged; tie quotes show the wrong number on the receipt; receipts drop the quote's details; a late dispute, a delete request or an in-flight photo can let data be cleared or kept wrongly. A handyman may confirm small (under $1,000) jobs in licensed categories under the handyman rules. Accepted residual (D-5553): when a request's first job is purged, later jobs on it lose their answers early.
- D-6305 (Fable ruled): the business statement test (T891) now expects a charge to be booked in the real month even when the test clock is moved ahead, because the ledger stamps the database's real time by design. A Stripe intent opened just by viewing the Confirm page, for a pick that ends meanwhile, is left unconfirmed (nothing charges a pick that has ended); cleaning it up is a stage-6 task.
- D-6335 to D-6338 (T925): a homeowner's details are no longer released, re-shown or given a call line when a cancel, close, card dispute or a team member's demotion happened a moment earlier; each race now has a test. Your call when convenient: today a card dispute that comes in after a business already got the details leaves the details visible in its portal (D-6338 item 1); say if a dispute or refund after the release should hide them.
- D-6390 (Fable ruled, stage 6): the owner-portal review becomes eight tasks (T982-T989: CSV export step-up, refund pool and refund audit, AI terms date, help-request audit, digest acknowledgment only on a real page open, expense double-submit guard, then a proof pass) plus two Gate C presentation tasks: T991, a proper "sign in needed" page in the site layout instead of a bare 401, and T992, tidier quote cards (same words, order and facts). The home form swap and the "What we cover" nav stay as they are.
- D-6458 (Fable ruled, stage 6 Gate C): starting a job re-checks, under the homeowner lock, that the request is still open, so a request closed a moment earlier by the no-reply clock never gets a new job; with a test that forces that timing. Not urgent: texts from such a job still pass the consent check.
- D-6464 (Fable ruled, stage 6): when one job on a request is in a trade Laftly doesn't cover, the whole request is closed today, so the homeowner's other jobs on it get no coverage answer; refusing only that job is a later change.
- D-6521 (Fable ruled, stage 6 Gate C list): a text that arrives just as its request closes is now handled safely (an emergency still gets the 911 text, a child's age still stops and purges, anything else is dropped); three related timing items stay on the Gate C list: a stale ordinary or beep-only text dropped on an ordinary close, the carrier vs web-chat lock order, and the web chat's homeowner-first lock order.
- D-6747 (T863, Fable accepted): when texting is off, a pick code emailed to a homeowner stops working once she replaces her email address; one narrow timing case remains, where an address replaced at the same instant as a check can let the old code pass once. Closing it is a later privacy task. Not urgent.
- D-6748 (T863): new draft wording on the pick-code page for the email code and the tapped call (English and Spanish), for your read when convenient.
- D-6732 (T568): the page-pick Done email, sent only when texts can't go to a homeowner who gave an update address, says "You'll see on your page when they accept." as its third sentence in place of the text's "We'll text you when they accept."; the Spanish `page_pick_done` and `page_pick_done_email` wording are drafts for your read when convenient. Not urgent.
- D-6924 (Fable, stage 6): every web-chat reply shows the brand twice ("Laftly: Laftly: ..."), because `request.html` adds the brand to text that already starts with it; done tests pin the page prefix, so the fix waits for a stage-6 harness task.
- D-6926 (Fable): who's-calling and missed-call texts will no longer be queued for a request that has only web-chat consent. Open for stage 6: a homeowner on web-and-email then gets no who's-calling message at all, since that text has no email form.
- D-6949 (T693): built D-6926's fix. A request opened only through the web chat now gets no who's-calling text and no missed-call text; the missed-call message goes by email when she has one on file. Still open for stage 6: such a homeowner gets no who's-calling message at all, because that text has no email version. Not urgent.
- D-7053 (Fable): on /request, English visitors see the Spanish consent draft and its "Borrador" note first (your revision notes asked for Spanish above English). Keep it, put English first, or make a separate Spanish request page? T809 waits for your answer.

## Home page copy touch-ups (T808, D-7043, December 10)

- Your home-page wording (D-3331) changed in three places: the first fairness promise no longer says the number point twice, the business heading now reads "Pay only when you confirm a pick" (the design spec and BIZ-030 require it), and the business fees show as the same fee card the business page uses. The amounts ($25 / $75 / $199) and the launch-offer line are unchanged.
- Left unchanged, because the spec fixes their wording (audit C items, H1 aside): H10 (quote page order line), B6 ("an Laftly masked number"), B8 ("This inbox is shared" heading), B11 (fee said three times on the business page), L1 (decision number in the legal version line), L2 (the "not reviewed by a lawyer" draft note), L3 (the "Hava" help question).
- D-7088 (Casey, Dec 10): answered D-7053, English consent first on /request; T809 builds it.
- The request page (/request) now shows the English texting consent first, then the Spanish draft with its review note (D-7048, your "English first."); the wording of both is unchanged.
- D-7175, D-7176 (T975): the web chat's text code now lasts ten minutes from the first send, allows five tries per code (a provider error uses a try) and works once. One small gap is left on purpose: if someone opts out in the few milliseconds between the last opt-out check and the request opening, that one web request still opens (it never permits a text). The case of two chats sharing one phone number at once closes when T939 compares the Verify ID.
- D-7202 (T499): the docs compaction check is lexical. It compares listed kinds of facts (IDs, paths, numbers, times, amounts, negations and the like) and has 13 written limits, for example a meaning change that keeps every word passes, and a compaction of a `docs/*.md` file the map does not name is not checked. Its review findings inside those limits are listed here rather than blocking the build. Full list: `docs/handoff/drafts/IMPL-T499/NOTES.md`, "Scope and accepted limits".
- D-7202 (T499 review): a number in a removed line also counts as kept when its target lines hold that number only inside a path or a line citation (for example "after 4 months" kept only as the citation docs/x.md:4). This is inside the check's limit 10 (it is lexical), so whoever writes or reviews a compaction checks numbers by eye.
- T628 compacted the `server` notes only in part: in-place wording cuts saved 4,522 bytes (3%) of the plan's expected 23 KB; the rest is merging task notes into their rules or owns lines, which removes lines, and lines 74 to 400 of app/server/NOTES.md are cited by number in the dated audits, so no line may go before line 400; see `left` in docs/reviews/doc-maps/T628.json; no taker promised (D-6769).
- D-7223 (T513): the brains README now says the brains are not locked in `kit/plan.lock`. The old name "Ask Hava" is left in 15 brain lines (cited lines, or the name inside a quotation or backticked text: contractor-lead-experience lines 106 and 132, deploy-operations lines 141, 142 and 149, email-deliverability lines 35, 37, 50, 62, 75, 86, 111, 117, 118 and 122); the compaction map's `left` lists them, and no task is promised to take them.
- D-7228 (T551): six expertise guides under `docs/brains/` were tightened and now say Laftly; the deeper sentence-by-sentence tightening of the legal, texting, payments and Postgres guides and one Rust-guide merge were left, listed in the `left` field of `docs/reviews/doc-maps/T551.json`, with no task named to take them (D-6769).
- D-7278: a clause of the changes file is parked: INT-020's "AI second opinion on scrubbed text" for business-intent messages (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:92`) is not built, because AI-028 allows no AI call before her consent text and ZIP check, so the widened phrase list alone answers business messages. Reopening it needs a pre-consent AI step code, a per-number budget and a new task.

## Monthly missed-cards email (T685, D-7261, D-7262, December 14)

- On the first of each month (Arizona date) a business that got at least 3 job requests last month and saw at least half close before it quoted gets one email to the owner, with the BIZ-044 sentence. It waits like the open-cards email when the day's email limit is above 90%.
- Gap (D-7247): the owner's on/off switch is stored and only the owner can change it, but no portal page shows the switch yet; no task is named to build it.
- Gap (D-7262): there is no page with the inbox steps for an existing business, so the "1-minute fix" link opens the business help page (/b/help), and the "second address" link opens /b/addresses.

## Ask Hava comes out of the code before your accounts are done (D-7316, December 15)

- The build renames every internal `askhava` name to `laftly` in one sweep before the account checkpoint finishes. `docs/account-checklist.md` now names the variables `LAFTLY_*` and the role `laftly_backup`, so you enter each name once.
- Please don't reply "accounts done" until you're told the rename has merged. The code still reads the old `ASKHAVA_*` names until then, so the test deploy won't start, which is expected.
- Hold the database URLs and the bootstrap step in the Railway section until the rename merges; any test database made before it is dropped and made again.

## Tidying the codebase layout (D-7332, December 16)

- You asked to fix how the code is organized. Fable chose the details: new rules so new files and notes stay short and easy to find, a few out-of-date pointers fixed, and six new tasks. Three small document tasks run before the account checkpoint (they cost no build time, since that step waits for you anyway); three code-layout tasks run after the last war game and before the hand-over guide.
- Nothing changes in how the service works for homeowners or businesses. Splitting the biggest code files waits until after go-live.
- The hold on "accounts done" is unchanged: wait until you're told the rename merged. Three document tasks now run before the rename, so that message comes a little later.
- Your quoted words in the spec's source notes were removed; each note still points to the decision line that holds the same words (D-7343).

## Emergency words that look like an address (D-7400, December 18)

- A security review found two ways a homeowner's emergency words could skip the 911 check because they looked like part of an address. "Ana 2 gas leak", sent while Laftly is waiting for her name and street, was treated as her name and address, so no 911 text went out. And "2 lines down hwy 95" had "2 lines down" thrown away as if it were a street name before "hwy", so the downed power line was missed.
- Now an address shape can only hide one kind of word: a single smoke or flame word that is part of a street name, like Smoke Tree, Smoky Hill or Flame Tree. Anything that reads as an emergency on its own ("gas leak", "lines down", "outlet sparking", "house on fire", "fires", "smoking") always gets the 911 check, wherever the numbers and street words are. A short reply after the name and a number skips the check only when it would really be saved as her address.
- Real addresses still work: "Testa 12 Sample Ave", "Testa 210 smoke tree" and a house number before Flame Tree or Burnt Store still don't set off the 911 text. A test now tries about 11,000 mixes of emergency words, numbers and street words and fails if any one of them skips the check.
- What it costs: a reply like "Zelda 21 smoke tree" (a one- or two-digit house number and no street word) now gets a 911 text it didn't need; when she replies SAFE she is asked for her name and address again, as already happens for "Smoke Tree Ave" with no number.
- Still open: a three-digit house number followed by a bare smoke word and nothing that marks a street ("Joe 400 smoke everywhere") still reads as an address, because it looks exactly like "Testa 210 smoke tree". Closing that would need a list of real street names, or would send needless 911 texts to real addresses. If you'd rather lean toward the extra 911 text there too, say so. (Changed December 26, 2026: that text now goes out. Only a real local street name, Smoketree or Smoke Tree, skips the check without a street word after it. A street with a smoke word that is missing from the list gets a 911 text it didn't need; the list is `app/intake/data/smoke_street_names.txt`.)
## Emergency pick email now goes right away (D-7403, December 17)

- Found in the security review (L-1477): when a homeowner picked a business on an EMERGENCY job, the business's first pick email was silently skipped, so it heard only from the 30-minute reminder and lost half its hour. That email now goes at once with "Accept by" 60 minutes later.
- Also fixed: if the database hiccups at the moment a pick email is sent, the email is now tried again instead of being lost for good.
- Nothing for you to do.
## A homeowner's typed phone number now reaches the code texter the same way it finds her (D-7402, December 18)

- A security review found that when a homeowner typed her number with spaces, brackets or dots to sign in (or in the web chat), Laftly found her record but asked the code service to text the number exactly as typed, so no code arrived. A few US area codes typed with a bare "+" could even have sent the code to a number in another country.
- Now the number is read once into the standard +1 form, and that same form both finds her record and gets the code. The texting service connector also refuses any number not in that form, so this mistake can't come back quietly.
- Nothing you need to do. Nothing changes for businesses.
## A second beeping-alarm question is now heard (D-7405, December 18)

- Before: if a homeowner texted that her alarm was beeping, answered "1" (a chirp), and later in the same request texted that it was beeping again, Laftly asked the chirp-or-alarm question a second time but ignored her answer. A "2" (an alarm that keeps going off) got no safety text and did not hold the cards.
- Now: her reply after the newest question is its answer, so "2" sends the 911 safety text and holds the cards until she replies SAFE. A reply with no new question in front of it is still not read as an answer.
- Claude decided this as a bug fix (the rule already says every beeping-alarm message gets the question); nothing for you to do.
## The nightly audit check now notices a deleted newest record (D-7404, December 18)

- The security review found that the nightly check of the audit trail only looked at the records still in the database. Someone with full database access could delete the newest record (or the last few), and the check still passed, even though the outside copy of that record was still in storage.
- The check now also looks in storage for copies that have no matching record, both in the gaps between records and just past the newest one. A copy with no record raises the same High alert as any other break. Normal gaps from cancelled saves have no copy, so they still pass.
- Still open: it looks 64 numbers past the newest record. A full list of stored copies, which would also catch a larger deleted run, needs the separate read key that comes with the Phase 2 storage setup.
## Reading "not safe", "not sure" and "ok?" in short safety answers (D-7406, December 18)

- A security review found that the short answers a homeowner gives during an emergency were each read by a separate piece of code, and each missed some ways of saying no or "I don't know". For example "No me siento segura", "ok?" and "I'm ok but we are not safe" ended the wait for SAFE; "this isn't normal, it's an emergency" was filed as a regular job; "it won't stop" and "dos" after the beeping-alarm question got no 911 text; and "no lo sé" was saved as No on "Is anything sparking?".
- Now all of them share one list of negation words, "not sure" phrases and question marks. A reply that is unclear is never taken as SAFE or as Yes: the wait goes on, or the question is asked again. "Not sure" is saved as Not sure, never as No.
- What it costs: a few replies that mean safe now keep the wait going, such as "No, we are safe" or "safe, not sure what to do next"; she is asked for SAFE again. We chose that because ending the wait by mistake would send cards before she is safe.
- The beeping-alarm question still treats anything other than "keeps going off" as a chirp, as the spec says, so "not sure" there sends no 911 text; the text sent just before the question already tells her to get out and call 911 for a loud alarm. If you'd rather an unsure answer there got the 911 text, say so.
## Refunds, disputes and releases after money comes back (D-7409, D-7410, December 18)

- Fixed from the security review's money findings. When Stripe first says a refund went through but a second look says it failed or was canceled, Laftly now treats it as not refunded: it books nothing, retries the refund within the hour, and never tells the business "refunded in full". Before, it trusted the first answer.
- A bank dispute that arrives before Laftly finished recording the charge is no longer quietly dropped. You get one alert, and Stripe keeps re-sending the dispute until it can be recorded.
- A homeowner's details are never released to a business whose fee was already refunded or disputed, even if Stripe re-sends the original payment message later.
- If a write after the money step fails, the result no longer hides that money moved: your refund press still says "refunded" (with an alert if its audit line could not be saved), and a business approving a card with its bank still gets the approval step.
## A failed lookup no longer counts as "nothing there" (D-7412, December 18)

- Before: when the database or the address vault had a hiccup, some code read the error as "this person has no email", "this business said no to texts" or "no pick email". The message was then dropped or expired for good instead of being tried again.
- Now: a hiccup makes the job wait and try again. Only a lookup that worked and truly found nothing still drops the message, as before.
- Also fixed: when an email to one of a business's people was refused, the others on the list were skipped. Now each one is tried.
- Nothing changes when everything works. A new check stops the "error means nothing there" pattern from coming back. This was Claude's judgement on a bug fix, not a change you asked for.
## Safety screens now read every word (D-7414, D-7415, D-7416, December 18)

- A safety voice call now goes when any danger in the message calls for one. Before, "the alarm is going off and the kitchen is on fire" placed no call, because only the first danger named was read (D-7414).
- A young person who answers the name-and-address question with their age and street ("I'm 15, 21 Sample Dr") is now stopped by the under-18 screen. Before, the address step hid their words and their details were stored (D-7414).
- In Spanish, "estoy en la secundaria por favor" is now read as a student, and is stopped. A parent who says "voy a la primaria, a recoger a mi hijo" is now read as running an errand, and is not stopped (D-7415).
- Requests written with hyphens ("gas-line", "smoke-detector") and wall removals said in other ways ("knock down the wall", "the wall was removed") are now kept from handymen, as the rules already intended (D-7416).
- Nothing changes in what you set up or decide.
## Texts, held emails and the Spanish Terms line (Hermes fixes, D-7417, D-7418, December 18)

- A text that hit the carrier's rate limit before a real refusal lost retries: two rate limits and one refusal left one retry instead of three. Now only real refusals count, so every failed text still gets its three retries 10, 20 and 30 minutes later (D-7417).
- When the email provider says the day's limit is used up, a business's welcome email (and its event, not-covered and help emails) now waits for the reset and goes then. Before, the background job gave up after a few tries, so a new business could miss its welcome and never start getting job cards (D-7418).
- A homeowner who picks a quote on a Spanish page now has her acceptance stored in Spanish with the Spanish line she saw ("Al elegir, usted acepta los Términos"). Before, it was always stored as English. The Terms text itself is still the English version, as for a text pick (D-7418).
## A homeowner's name is now removed however it is typed (D-7419, December 18)

- Before: Laftly removed a homeowner's name from her texts only when the word matched exactly. If her name on file was "José" and she typed "Jose", if she first wrote "this is Steve's phone" and later just "Steve", or if she wrote "Ana/Bob" or "the Ortiz family" (name on file "Ana Ortiz-Rosa"), the name stayed in the text the AI and the business see.
- Now: names are compared with accents, capitals and a trailing 's ignored, and a name joined to another word by a mark like / - & + . is still found, so all of those are removed. Age words and opt-out words are still never removed, so the under-13 stop and STOP keep working.
- What this costs: a word that contains her name after a mark, like "Rosa-colored" for a homeowner named Rosa, is now removed too. Claude decided this as a bug fix (the rule already says her name is always removed); nothing for you to do.
## A counted complaint goes to the business the report was about (D-7421, December 18)

- When a homeowner reports a problem and the job is later picked again (for example the first business didn't show up and she picked another), pressing "Count as a complaint" used to record it against the newest business on the job, not the one she reported. It now counts against the business that was on the job when she sent the report.
- Nothing else about counting complaints changes: still one per job, still only when you press the button.
## A business sign-up is saved all at once or not at all (D-7423, December 18)

- Before: if something failed part way through a business sign-up (for example the text phone was already used by another business), Laftly kept a half-made business with no owner, and each retry made another.
- Now the whole sign-up (business, owner, phone, consent, review links and the email check) is saved together, so a failure keeps nothing and the person can simply try again.
- Still open: a phone number another business already uses shows the general error page, not a message on the form saying so. That needs new wording in English and Spanish.
## An emergency address that arrives early is not asked for again (D-7424, December 18)

- On an emergency job, if a business was picked before the homeowner gave her street address, Laftly asks her for it. If her address text arrived in the few seconds before that question went out, she was asked again anyway and the business details waited until she answered a second time.
- Now Laftly sees that the address is already in, releases the details, and sends no second question.
## Key rotation now covers the homeowner's typed email addresses (D-7422, December 18)

- When the main encryption key is replaced, Laftly re-encrypts every stored contact detail under the new key before the old one is removed. Two places were missed: the email a homeowner types in her text or web chat, and the update email from her quote page. Removing the old key would have made those two addresses unreadable.
- They are now re-encrypted with everything else, and a check fails the build if a new encrypted column is ever added without being covered.
## Look-alike letters and numbers can no longer slip past the screens (D-7425, D-7426, December 18)

- Every check that looks for a phone number, email, web link or banned word now reads text the same way, so a phone number typed in another alphabet's digits, wide characters, unusual dashes or hidden characters is caught everywhere, not just in some places.
- The AI-written text and the business "about us" line now also catch the Spanish forms of "vetted", "best", "fees" and "licensed", and number words joined by dots or commas.
- One side effect on purpose: an AI-written line with a long date or time spelled in digits (7 or more digits) now falls back to the plain wording, the same as a phone number would. Nothing a homeowner or business types changes.
- A new npm advisory on `semver` turned the nightly check red and would have failed every task's checks. A fixed version already existed, so the developer lint tools now lock semver 7.8.6 (D-7379). Nothing in the live app changes; nothing needs you.
- T299 (the AI wiring task) stopped at its start because your doc cleanup moved two notes its saved work also edited. The overseer merged the cleanup into the saved work (notes only, no code), so the next try picks up the reviewed work instead of redoing about 6M tokens of it (D-7428). Nothing needs you.
- When a homeowner picks an answer like "Strange noise or smell", Laftly now always asks "What kind of smell?" next, even if that answer was the 8th question or the trade's question list was later rearranged, so a gas or burning answer always gets the 911 text (D-7440). Today's question lists already worked; this guards future edits. Nothing needs you.
- The check that stops Hermes fixes from switching tests off could be fooled by adding spaces inside an attribute (`# [ignore]` instead of `#[ignore]`). The plan now reads those lines with spaces removed and also refuses a few related tricks, before the task that builds the check tries again (D-7446). Nothing needs you.
- The AI wiring task (T299) was stopped by one security test that failed once and then passed every time it was rerun. The cause turned out to be the test itself: a fake 6-digit code it looks for sometimes appears by chance inside a database timing number. A small harness task makes the code count only when it isn't part of a longer number, makes the test name what it found, and keeps the full failure output (D-7447). A code that really leaked would still be caught. Nothing needs you.
- The task that switches on the Hermes fix intake (T1020) stopped because two small git steps it needs live in a file another, finished task owned. The plan now lets T1020 add just those two steps there, each with a test, before it tries again (D-7458). Nothing needs you.
- One build check test sometimes failed by chance (about 1 run in 280) because a made-up branch name it uses could, by luck, match a real one. That chance failure cost a finished, reviewed task (T1006) its attempt, and the task had to start over. A tiny harness task fixes the test's made-up name so it can never match (D-7464). Known gap: the runner still throws away reviewed work when a chance failure like this sends a task back to the queue; that gets fixed if it happens again. Nothing needs you.
- The task that switches on the Hermes fix intake (T1020) stopped again: an existing test insists the switch stays off, and a review found a few more gaps (a retried fix would wrongly fail its final check, and its git pushes needed the same safety settings as the runner's other pushes). T1020 now builds everything with the switch still off and closes those gaps; a small new task (T1025) then turns the switch on and updates that one test (D-7471). Nothing needs you.
- Until now, each new text or email with a quote-page link turned off the homeowner's earlier link, so a page she had open stopped working when the next quote came in. Now every message about a job carries the same link, and older messages keep working until 30 days after the job closes (D-7605). The exception: if she mistyped her email and corrects it, her links change at once, so whoever got the wrong email loses her page while her own browser is taken to the new link. There is still no button to turn off one job's link by hand; that would be a new feature. Nothing needs you.
- An emergency pick made just before 8 p.m. of a business that doesn't take night emergencies could miss the cutoff by seconds, so nobody was told before its 60 minutes ran out. Its email now still goes, without a text, if it is sent within 10 minutes of the pick (D-7599). If our system is behind by more than that, the pick still ends on time and the homeowner is told, but it counts as a missed pick for the business. Nothing needs you.
## The AI reads what she asked for, never her ZIP code (D-7601, December 22)

- When a homeowner's first message doesn't name a trade we recognize ("water gets in at the top of the house in storms"), Laftly used to ask the AI about her next reply, which is usually just her ZIP code. The ZIP is not supposed to go to an AI at all. Only the fake test AI ever received one.
- Now the AI reads her first message, plus anything she adds later, with any ZIP code taken out. If there is nothing to read, no AI call is made and she is asked what kind of work it is.
- Her first message is kept, cleaned of contact details, so the business sees it on the job card. If the request closes without a job, the message is deleted.
- Side effect: any other 5-digit number in that message (a model number, say) is taken out too. A price written with a dollar sign stays.
- Not caught: a ZIP written out in words ("eight six four oh three"), with dashes inside, or in spaced digits right next to another number.
## Laftly checks the kind of work before it goes to businesses (D-7602, December 22)

- The word rules can pick the wrong trade: "the hall ceiling is leaking" reads as plumbing when it may be the roof. Now the AI also reads each first message, once. When it is sure of a different trade, she is asked: "Laftly: What kind of work is this mostly? Reply with the number or a few words. 1) roof repair 2) plumbing". No business hears anything until she answers.
- When the AI is off, slow or unsure, or agrees, she gets the same texts as before.
- "Neither" or "both" gets the question once more. After that Laftly goes with the kind of work her own words named (the AI's pick if she named two kinds), tells her so, and she can text CLOSE. "Both" does not start a second job.
- When the AI is not sure enough, the word rules' choice still goes out without a question.
- Every request now waits for that reading right after the ZIP code: 3 seconds at most by default.
- The Spanish line is a draft and waits for your native-speaker review with the other Spanish texts.
- When she turns down a kind of work ("not plumbing", "I don't want a plumber", "no es plomería"), she is asked once more. If her next answer still names none, or she says "not sure", this happens (D-7609, D-7614):
  - Another kind on the list was named by her own words, or the AI was very sure of it: Laftly goes with that one.
  - The only other kind is one the AI was less sure of: Laftly still goes with the kind she turned down, because the AI's less sure guess is never picked for her.
  - She turned down every kind: Laftly goes with the one it would have used anyway, normally the kind her own words named.
  - Each time she is told which kind it is, and she can text CLOSE.
- After she switches the kind of work, a later text about the same problem stays with her job. If her first message named two problems, a later text about the one left out opens a job of its own.
- She is now also asked which kind of work it is when the AI is fairly sure, not only very sure, that it is something else (D-7614). In a first test this caught about a third of the requests that would have gone to the wrong kind of business; about 1 request in 100 gets a question it did not need. The AI's less sure guess is listed last, and Laftly never picks it for her.
- If she mistypes her email and then presses "Get updates by text only" instead of correcting it, whoever got that email now loses her quote page at once (D-7610). Her own browser is taken to the new link. Emails still carry the link before she confirms the address, because that link is how she confirms it.
- When the AI answers "this fits none of our kinds of work", the health page no longer counts that as an AI error (D-7611). Real errors still show.
- **D-7615** (December 22, 2026): PR #55, the October expert library, is closed without merging and its branch is kept. Queued for when the build resumes: the AI's one follow-up question, which intake allows but never asks today. Open for the lawyer: whether an alarm business that holds only a BTR certificate may sign up.
- **D-7628** (December 23, 2026): a homeowner who texts only "huele a gas" now gets the 911 text in Spanish; before, it went in English. "Mi medidor de gas está silbando" (the meter is hissing) now counts as an emergency too. If you ever want the 911 text to carry both languages at once, that is a wording change for you to approve; it is not planned.
- **D-7632** (December 23, 2026): when a business has no name we can show, her text about that pick used to never go out. It now says "The business you picked" (Spanish "El negocio que eligió"), "the other business you chose" ("el otro negocio que eligió") for her backup, or "A business" ("Un negocio") in her list of quotes. The Spanish is a draft for your native-speaker review.
- The 911 text no longer goes out for a stove burner in Spanish, a "sparkling new" outlet, a non-smoking home, a smoked brisket, or a car or burglar alarm said in Spanish (D-7632). A Spanish "alarma de seguridad" still gets it, because it also means a safety alarm. "My outlet is sparkling" still gets it, because she may mean sparking.
- **D-7633** (December 23, 2026): texts now stop earlier in the evening for some out-of-town area codes, because part of each area is an hour or more ahead: 334 (Alabama), 219 (Indiana), 458 (Oregon), 250, 236, 257, 672 and 778 (British Columbia), 367 and 581 (Quebec), and 306, 639 and 474 (Saskatchewan). Phenix City, Alabama is in the Central zone by law but runs on Eastern time, so we go by the clock people there use. Arizona numbers are not affected.
- **D-7647** (December 23, 2026): the accessibility check, which takes about 30 minutes, no longer repeats itself when a branch takes in the newest main and not one byte of the branch changes. It still runs in full whenever anything differs, whenever GitHub can't be read, and on main every night.
- **D-7645** (December 23, 2026): the welcome email told a new business to save the "attached" contact card, but nothing is attached: the card is a link. It now says "Save the contact card linked at the end of this email". The email is in English only, so there is no Spanish to check. Also, a Google link with a profile number is now saved as that number alone, so a search added to it is never shown, and a business whose state record has no usable phone number is offered the email or letter step instead of a text that could never arrive.
- **D-7641** (December 23, 2026): the check that keeps phone numbers, addresses, gate codes and links off job cards and quote notes now catches more ways of writing them, such as "Gate code 4,412", "x.com/joe" and "4521A Elm Street". It no longer bounces "Pump replaced. Net price below" or "Walls are white. Power washing needed." A homeowner can no longer add a line that looks like Laftly's own, such as "No introduction fee for this job."
  - New words on the quote form: "Keep each package name to 100 characters or fewer." The quote form is in English only today. The Spanish, for when it has a Spanish version, is a draft for your native-speaker review: "Use 100 caracteres o menos en el nombre de cada paquete."
- **D-7644** (December 23, 2026): when a business withdraws its quote and another business sends one, the homeowner is now texted about the new quote; before, she heard nothing because the count was the same. New text for this, English and a Spanish draft for your native-speaker review:
  - "You now have 1 quote for request 1001. 1 of 4 businesses has quoted so far. See it here: ..."
  - "Ya tiene 1 cotización de la solicitud 1001. 1 de 4 negocios ha cotizado hasta ahora. Véala aquí: ..."
  - Also, a business that pauses after getting a job card still counts as covering that job, so its card no longer goes to businesses that asked only for jobs nobody else covers.
- **D-7646** (December 23, 2026): on a Spanish request, the page where she types her pick code now shows its headings, its status lines, the hint for a texted code and the "Send a new code" button in Spanish. All of it is a draft for your native-speaker review. The field labels, the error messages by the fields and "Finish my pick" on that page are still in English; they wait for your redesign. The new Spanish, with the English it stands for:
  - "Finish your pick for request 1042" / "Termine de elegir para la solicitud 1042" (the browser tab's title stays English, like the rest of the page)
  - "You picked quote #2." / "Usted eligió la cotización #2."
  - "Fix this to finish your pick" / "Corrija esto para terminar de elegir"
  - "Send a new code" / "Enviar otro código"; "Send a new code by email" / "Enviar otro código por correo"
  - "Call me with the code instead" / "Llámenme con el código"; "Call me with a new code" / "Llámenme con otro código" (the reader is the one speaking)
  - "Get help" / "Pida ayuda"
  - "Type or paste the code from our text, or your phone may fill it in. It works for 10 minutes. If it runs out, press "Send a new code". You won't lose your answers." / "Escriba o pegue el código de nuestro mensaje de texto, o su teléfono puede ponerlo solo. Sirve por 10 minutos. Si se vence, toque "Enviar otro código". No perderá sus respuestas."
  - "Type or paste the 6-digit code we sent you. ..." / "Escriba o pegue el código de 6 dígitos que le mandamos. Sirve por 10 minutos. Puede pedir otro sin perder sus respuestas."
  - "Enter the code from our email. ..." / "Ingrese el código del correo. Es válido por 10 minutos. Puede pedir otro sin perder sus respuestas."
  - "Enter the code you heard. ..." / "Ingrese el código que escuchó. Es válido por 10 minutos. Puede pedir otro sin perder sus respuestas."
  - "Enter the 6-digit code from our email." / "Ingrese el código de 6 dígitos del correo."; "Enter the 6-digit code you heard." / "Ingrese el código de 6 dígitos que escuchó."
  - "Nothing was picked, and no code was sent. Picking on this page isn't open yet." / "No se eligió nada y no se mandó ningún código. Todavía no se puede elegir en esta página."
  - "We texted a 6-digit code to your phone. Type it below to finish your pick." / "Le mandamos un código de 6 dígitos por mensaje de texto. Escríbalo abajo para terminar de elegir."
  - "We emailed you a 6-digit code. Enter it below to finish your pick." / "Le mandamos un código de 6 dígitos por correo. Escríbalo abajo para terminar de elegir."
  - "We called your phone with a 6-digit code. Enter it below to finish your pick." / "Le llamamos con un código de 6 dígitos. Escríbalo abajo para terminar de elegir."
  - "We can't send your code here. You haven't picked a quote yet." / "No podemos mandarle el código aquí. Todavía no ha elegido ninguna cotización."
  - "We can call your phone and read you the code." / "Le podemos llamar para leerle el código."
  - "We can't place the call right now. Calls stop at night and after a daily limit." / "No podemos llamarle ahora. Las llamadas paran de noche y después de un límite diario."
  - "We can't text your phone right now, so no code was sent and nothing was picked." / "Ahora no podemos mandarle mensajes de texto, así que no se mandó ningún código y no se eligió nada."
  - "You already have a pick, and that business has accepted it. Your pick stays as it is." / "Usted ya eligió, y ese negocio ya aceptó. Su elección se queda como está."
  - "That code didn't match 5 times, so new codes are paused for 15 minutes. After that, press "Send a new code"." / "Ya van 5 códigos incorrectos, así que los códigos nuevos están en pausa por 15 minutos. Después, toque "Enviar otro código"."
  - The same line after a called code (new in English too): it ends "press "Call me with a new code"." / "toque "Llámenme con otro código"."
  - "That's 5 wrong codes. Wait 15 minutes, then ask for a new code by email." / "Ya van 5 códigos incorrectos. Espere 15 minutos y pida otro por correo."
  - "We've sent as many codes as we can today. Please try again tomorrow." / "Ya mandamos todos los códigos que podemos hoy. Inténtelo de nuevo mañana."
  - "We couldn't send the code. Press "Send a new code" to try again." / "No pudimos mandar el código. Toque "Enviar otro código" para intentarlo otra vez."
  - "We couldn't email the code. Press "Send a new code by email" to try again." / "No pudimos mandar el código por correo. Toque "Enviar otro código por correo" para intentarlo otra vez."
  - "This quote can't be picked right now, so your pick didn't go through. Go back to your quotes to see where things stand." / "Ahora no se puede elegir esta cotización, así que su elección no se guardó. Vuelva a sus cotizaciones para ver cómo va todo."
- **D-7646**: Spanish now says "usted" everywhere, in texts, emails and pages. The pick-code page was the one place that said "tú". The rule is in the voice guide (`docs/voice.md`).
- When a business ticks "Save this card" and that box can't be checked because of a fault on our side, the payment now goes through and the page says the card wasn't saved (D-7646). Before, the press failed after the job had already moved.
- **D-7655** (December 23, 2026): the optional "auto-confirm and pay if picked" box is not switched on yet, and a check found seven small faults in the code behind it. No one has been charged by it. They are now part of the work that must be done before it goes live: a business is only told its box was turned off when it really was, a second run never charges twice or loses track of a payment, and a declined automatic charge goes quietly back to the normal Confirm step. Also added: a business whose license or account is no longer good is not charged, and if Stripe warns of fraud on an automatic charge, the business is refunded and the homeowner goes back to her quotes at once.
- **D-7663**: the secret behind your authenticator app's codes is now stored encrypted. `server bootstrap-owner` therefore needs the two vault keys set first. Keep the paper copy of `VAULT_KEY`: without it your app's codes stop working, and there is no page yet to add a second way to sign in.
- When the home page's numbers are more than a minute old, one visitor's page fetches new ones and everyone else sees the last ones for that moment (D-7652). Before, every visitor's page fetched them at once.
- **D-7674**: a check of the finished code found that none of your owner pages would have opened on the real server, because the database user the site runs as was not allowed to record that you are signed in. Our tests use an all-powerful database user, so they never noticed. It is fixed, and a new test now checks every database command in the app against that limited user's real permissions.
- **D-7675**: you now have a "Sign-in methods" page, linked from the owner home and settings. It adds a passkey (fingerprint, face or security key) or another authenticator app, and removes one while at least two stay. Add a second one right after your first sign-in: until then a warning stays on your home page, and your paper recovery codes do not work. Each change signs out your other devices and raises an alert, so you would see one you did not make.
- **D-7678**: when the site asks you to confirm it's you, you can now use your passkey instead of typing a code. Before, only a code worked.
- **D-7680**: if you lose every sign-in method, two paper recovery codes now get you back in for good. The first code signs you in; within 30 minutes a second one lets you add a new passkey or app. The new method starts to work 24 hours later, so a thief with your password and two codes cannot take over at once: your home page shows the waiting method, an alert is raised, and you can remove it from any device that still works. You approved this on December 25, and the alert also reaches your phone, as an email to your alert address.
- **D-7686**: you can now change your owner password at "Sign-in methods", "Change your password". It asks for a fresh code or passkey and your current password, and signs out every other device. When your paper codes run low, `server new-recovery-codes` prints ten new ones and the old ones stop working. **Still missing:** if you forget the owner password, there is no way back in today. Keep it in your password manager. A reset command that asks for your authenticator code or a paper code is the proposed next step.
- **D-7687**: a forgotten owner password now has a way back, which closes the gap in D-7686 above. On the server, `server reset-owner-password` asks for a new password twice, then a code from your authenticator app or one unused paper code. It signs you out everywhere and puts an alert on your owner home. One case still has no way back: a forgotten password when a passkey is your only sign-in method, so keep an authenticator app too. The alert also reaches your phone, which you approved on December 25.
- **D-7649** (December 23, 2026): fixes to texts and emails.
  - The Spanish text to a business whose job was canceled said its "número de llamadas" (how many calls) had stopped working. It now says "el número de teléfono de ese trabajo ya no funciona". The Spanish is a draft for your native-speaker review.
  - The email-limit alert to you could say "at 70%" when use had already dropped back. It now says: "Laftly email use passed its alert level earlier and is below it now. If this happens often, upgrade the email plan in the provider dashboard."
  - Once a homeowner answers SAFE, a text still waiting to ask for SAFE is no longer sent.
- **D-7650** (December 23, 2026): the automatic call to your phone about a critical safety alert can now ring a second time, but only when the phone company never told us whether the first call went through. If neither call is ever confirmed, a High alert in the owner portal says so. The "Call from the Laftly number" button never rings the homeowner twice for one press; if nothing happens, press it again. A business whose state record is missing its town or ZIP code is no longer offered a letter, since it could not arrive. The test copy of Laftly can no longer send real email at all.
- **D-7665** (December 24, 2026): a homeowner's page has a new line, shown when more than 20 different picks come from one internet address in an hour. Drafts for your review, the Spanish by a native speaker:
  - "We can't save more changes to your pick right now, so nothing was picked and no code was sent. Please try again in an hour." / "Ahora no podemos guardar más cambios a su elección, así que no se eligió nada y no se mandó ningún código. Inténtelo de nuevo en una hora."
- **D-7658** (December 25, 2026): how long small technical records are kept. Until now these were never deleted. A lawyer should read this list before launch, together with the privacy policy, which does not name them yet:
  - Wrong PIN tries on the masked phone lines (a scrambled code of the caller's number, never the number itself), and refused LINK texts: 7 days.
  - The record of each PIN try of one call: 7 days.
  - The counters that limit how often the AI is called for a person, a request or a job: 7 days after the last use, and a refused try counts as a use. Each of these counters ages by itself: one that nothing asks for in 7 days starts again, even if it was used up and even while the same request makes other AI calls. The daily limits still apply.
  - A web chat session: 7 days after it starts. If a consent record points to it, the row stays as long as that consent record, but the part that ties it to the person's browser is erased.
  - The record that a sign-in or confirm code was sent (never the code itself): 30 days, also after someone uses "Delete my data".
- **D-7682** (December 25, 2026): the business sign-up now says what is wrong in three more cases. The Spanish words are drafts for a native speaker.
  - A licensed trade with no ROC number comes back at once: "Enter your ROC license number." / "Escriba su número de licencia del ROC." Before, the business was signed up and then stuck.
  - A business that changes its form but keeps the text phone from the sign-up it already started used to get an error page. It now reads: "That phone is on the sign-up you already started. Use another phone, or choose email only." / "Ese teléfono ya está en el registro que usted empezó. Use otro teléfono o elija solo correo electrónico."
  - If its license no longer covers a job it ticked, the page says: "Nothing was saved. Your license does not cover some of these job types. Check the list and save again." / "No se guardó nada. Su licencia no cubre algunos de estos tipos de trabajo. Revise la lista y guarde de nuevo." That page is in English only today, so the Spanish waits until it has a Spanish version.
  - Before the first state license list is loaded, a licensed business still can't finish signing up, but its number is now kept and checked the next time it continues. "ROC list imported" is on the checklists for restarting the build and for going live.
- **D-7657** (December 25, 2026): when someone on a business's team links a new phone, the owner now gets the email about it. Before, that email could never go out, because it needed digits of the number that we don't keep. "{member}" is the teammate's sign-in email address, or "Someone on your team" if we can't read it. Drafts for your review, the Spanish by a native speaker:
  - "{member} linked a new phone to {business} on Laftly. It works only after you approve it: {link}" / "{member} vinculó un teléfono nuevo a {business} en Laftly. Solo funcionará cuando usted lo apruebe: {link}"
  - With no name to show: "Someone on your team" and "your business" / "Alguien de su equipo" and "su negocio".
- **D-7670** (December 25, 2026): business home pages, your scorecard and the old-data clean-up stay quick as records grow. Nothing you see changes.
- **D-7672** (December 25, 2026): texting-permission and opt-out records are kept 5 years after our last message to a number. A number we never texted, and that never texted us, had no such date, so its records were never deleted. Its 5 years now run from the newest permission or opt-out we have for it. When we change the key that scrambles phone numbers, old opt-outs are now carried over to the new key, so they still count for the right person. A number that opted out still stays on the do-not-text list for good. A number's newest STOP or START record is still kept past the 5 years; a planned task (T821) lets an old START go.
  - **Our own addition, longer than the rule:** a permission, an opt-out, a START text or a new request that comes after the last message also starts the 5 years again. So a person who asks for work today, before our first text, does not lose the record of an old permission or opt-out the same night. This keeps some records longer than "5 years after our last text".
  - **For the lawyer reading the retention periods before launch:** the "Your data" page says "kept locked for 5 years after our last text", and the privacy policy says "5 years after our last message to that number". Neither mentions a number we never texted, nor this addition. Please check whether the addition may stay and whether both texts need a line about it.
- **D-7676** (December 25, 2026): when someone types a phone number in the web chat and never proves it is theirs with the texted code, we now delete that number 48 hours after it was typed. Before, it stayed for good. It is deleted once a day, so it is gone 2 to 3 days after it was typed. We keep it if anything shows a real person or real work behind it: a right code (also when no request follows, because the limit on new requests is reached or the person said they are under 18), a request, a job, a texting permission, an opt-out, a name, a message or a request for help. If someone types the same number again, or it is being used at that moment, we wait until a day after the last use. The owner later set the period for verified web chat numbers in D-7708. For the lawyer reading the retention periods before launch: the privacy policy does not name this period yet.
- **D-7668** (December 24, 2026): the test site will be able to send real email, but only to addresses you list. Anything addressed to anyone else is stopped before it leaves, and the stop is written down. Nothing to do now. When you set up the test accounts, you'll add a sending domain and a Resend key made just for the test site. Later Claude sends you one message with two settings to fill in, the first being the list with your own email addresses. Until then, no email arrives from the test site. No real homeowner or business gets an email before you say go live.
- **D-7654** (December 23, 2026): a safety fix to the automatic checks. They skip slow steps when the same code already passed, and a file added in the wrong folder could have faked that "already passed" answer. That way in is now closed. Nothing changes for customers, and there is nothing for you to do. A small queued task, T1023, was also dropped because its work was already done.
- **D-7690** (December 25, 2026): when someone writes that a person or a pet is hurt or trapped, in any trade, Laftly now answers with a 911 text of its own, as you approved. The job waits until they reply SAFE, as after a gas or smoke message. The job card says only "911 text sent: person hurt or trapped". The automatic safety call stays for gas, smoke, fire, carbon monoxide and electrical danger only.
  - English: "Laftly: Laftly isn't an emergency service. If anyone is hurt or trapped, call 911 now. Reply SAFE when everyone is safe."
  - Spanish, a draft for a native speaker: "Laftly: Laftly no es un servicio de emergencia. Si hay alguien herido o atrapado, llame al 911 ahora. Responda SEGURO cuando todos estén a salvo."
  - If someone reports gas or fire while a hurt person's job is waiting for SAFE, they also get the older text, because only that one says to get everyone out.
  - A fall counts too: "my mom fell in the shower" gets the 911 text, but "my mom fell and we need grab bars" is treated as a job.
  - It can't catch every way to say it, and it will sometimes answer a message that was no emergency, such as "my husband is injured and can't mow".
  - It does not answer illness, such as a heart attack, chest pain or an overdose, or someone writing about suicide, unless the message also says the person is unconscious or not breathing. Tell us if you want a 911 text for those too.

- **D-7703, provider terms.** If a save loses its response, resending that same form records the review once. Open a fresh form for a new review or a correction. This also lets you deliberately record unchanged terms again.

## Disputes with no deadline (D-7708, December 27, 2026)

If Stripe sends a dispute without a deadline, Laftly records it, blocks refunds and leaves the evidence for the owner to submit. The 90-day alert for a dispute still open runs from the date the dispute opened in this case. The alert does not set a submission deadline.

## Unused phone numbers in web chat (D-7708, December 27, 2026)

The owner approved 48 hours after the latest successful verification. The daily cleanup can therefore remove an unused number two to three days after verification. Active chats, pending work, recent use, holds, consent, opt-outs and linked records still protect it. Older verified numbers without a tracking record have no reliable verification time. This change leaves them alone. The privacy policy needs review before launch.

## Requests and package choices (D-7712, December 28, 2026)

I limited the initial privacy hint to the first question so it does not contradict a later address request. The quote page stops promising updates once a request closes. If a backup quote requires a package, the homeowner must pick that package themselves. The saved backup identifies only a business, so Laftly cannot safely choose a price for them.

## Business review links (D-7716, December 28, 2026)

A Google or Yelp link with more than three layers of encoding is refused even if the underlying text is harmless. A business can use its direct profile link instead.

## Interrupted payment checks and quote updates (D-7715, December 28, 2026)

The nightly comparison can resume after a long listing without starting over. The prices and refund rules stay the same. The quote page now announces edits and explains that customers choose a package on the page after getting a link by text.

- D-7718 (December 29, 2026). Please review the full-job certification beside the handyman price. The existing under-$1,000 rule still applies to the entire handyman category. T687 expects higher limits for licensed businesses in that category. Should the category rule change?
- D-7720. The away setting accepts today or later in Arizona. Clear the field and save to end the notice early. The page still shows the last saved date after it expires.

## File limits and reconciliation (D-7726)

All checked modules now have the same 800-line limit. Only queued migration numbers moved. The ledger index allows refunds and reversals to share a Stripe ID. Its two-second timeout limits how long it waits for the lock. Once it holds that lock, writes wait until the index finishes. Check the write window on a representative ledger before deploying.

## Pre-build review (D-7727)

The three missing documents were already in the archive. The checks now follow the moves. Each file with a coverage minimum must still meet it on its own. Its combined coverage with extracted production code must meet the same minimum. The four moved mutation targets are located again. Their actual mutation runs and instrumented coverage measurements remain for CI.

The local PostgreSQL 16 test runtime lacked LLVM 19. The role-query test passed with JIT disabled for that connection. The test environment maintainer should provide the matching LLVM runtime or document JIT-off connections for that fixture. No shared database settings changed.

## Lint tools (D-7729, December 29, 2026)

The four integration drafts now use minimatch 11.0.25 for linting. The earlier version failed the npm check. The update keeps the existing packages, licenses and audit rules. It does not affect customer requests or the production image.

## Build resumed (D-7733, December 31, 2026)

The build restarts one task at a time instead of five, because most of the first 70 fixes touch the same files. After 10 finished tasks we measure and may go to two. You can ask for more at any time.

## The tree-on-a-power-line text (D-7748, January 1, 2027)

The fix for the wider 911 words was one file too big, so the part that sends a homeowner "Stay away from the line and anything touching it. Call 911 now." is its own small task, T1311. Business phones still get it from the first task. The safety-texts fix that was stopped by a test problem goes back in the queue.

## Five fixes re-cut before they start (D-7749, January 1, 2027)

Five of the next ten fixes needed files they weren't allowed to touch, so they would have stopped halfway. They are corrected, and three pieces became small tasks of their own: telling a customer to try tomorrow when every business is paused, grouping repeat safety reports so your phone isn't pushed each time, and asking for a missing address on the page when a customer doesn't text. Until the second one is built, every safety report pushes your phone. Nothing you asked for was dropped.

## A danger warning is never held overnight (D-7750, January 1, 2027)

When a customer says yes to "is anything sparking or smoking?", the warning to leave and call 911 now goes out at any hour. As first planned, a text at night would have waited until morning.

## Stopped work is kept again (D-7751, January 1, 2027)

When a task stops, its work is saved so the next try can carry on. A setting in the newer build tool had been blocking that since the build resumed, so the safety-texts fix (T1090) was built from scratch each time. Saving should work again if that setting is a plain on or off, which the next stopped task will show, and the check that keeps secrets out of the public repository is as strict as before.

## The wider 911 wording is two tasks (D-7752, January 1, 2027)

It was too much for one go and ran out of room with one small fix left. The new words come first (T1092), then the warnings after Laftly's own danger questions and to business phones (T1315). Nothing is dropped.

## Why nothing could finish on January 1 (D-7753)

The tool that runs each build session was upgraded on December 25, during the pause. The new version changes some git settings, which broke 65 of the build's own checks at the end of every task and stopped unfinished work from being saved. We are back on the version the build used from November 12 to December 20, and the checks no longer depend on those settings.

## Reviewers are told not to change the work (D-7754, January 2, 2027)

One try of the safety-texts fix (T1090) was lost because, it seems, its reviewer made a small correction itself, which the build's safety check refuses. Every reviewer is now told to write such things down instead, and if it still happens, the build can usually say what went wrong and how to fix it. A test that failed when it ran across the top of the hour, and held up T1092 by about an hour and a half, is fixed too.

## A pick is not stuck when card payments go down (D-7755, January 2, 2027)

Checking the next fixes before they are built found that five could not be finished as planned. The one that mattered: if Stripe went down while a business was accepting a pick, the plan could have left that pick held for good, or ended it within minutes of Stripe coming back. That fix is now two tasks (T1109, then T1316). Laftly keeps trying to open the payment by itself, and the business gets its time back; only a press ever charges.

## Small fixes to the build's own speed (D-7756, January 2, 2027)

About an hour of testing runs before most tasks start. Most of that is the tests themselves, so there is no quick way to halve it. Three small jobs are planned: reuse more of the last build, make sure no task runs into GitHub's six-hour limit, and catch a bad plan change before it reaches the main copy. Two bigger ideas were looked at and dropped because they would cost more than they save.
