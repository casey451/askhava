# Accounts and contact sharing: what was decided, and why

**Not built yet.** These are the rulings behind D-7705 (contact sharing) and D-7706 (sign-in and accounts), December 27, 2026. Read this when a task looks odd and you want to know why before you "fix" it. The rules themselves are in `docs/spec/`; if this page and a rule differ, the rule wins. A ruling here changes only by a plan change.

"R" is a ruling. "Refused" means someone proposed it, and it was turned down for the reason given.

## Sharing the customer's contact

| # | Ruling | Why |
|---|---|---|
| R1 | The customer shares **one** contact, their choice: the phone used for the request, or an email they type. Phone is listed first; neither is preselected | It shares the least that still lets a business reach them. "Both" is postponed |
| R2 | No masked or direct mode, and no table for one. Every pick releases the chosen contact. The masked-line code stays, unused (CALL-026). One setting, `share_phone`, serves R14 only | One way of sharing needs one set of legal words. A switch would need two |
| R14 | If Twilio refuses number sharing, `share_phone` goes false and picks are email only. The masked line never comes back. A 30951 refusal means the existing web-and-email mode and the owner's choice | The owner turned the masked line down |
| R3 | One open request per number stays. A second job at the same saved place joins the open request; another address is refused in plain words | The sealed copy (T1031 to T1034) and the fresh start (T1043) already close the address leaks. An address per job touches intake, picks and calls, and is postponed |
| R20 | Customer pages, texts and emails say only "Free for you." The homeowner terms, privacy policy and SMS terms say once, with no amount, that businesses pay | Customers pay nothing. The legal pages still say who does |
| R21 | "Accepts" stays everywhere; no page says "says yes" | The rules already use it |

One release design serves all of this. `picks` never holds the phone: `privacy` seals it into the copy. That is why the picks `Release` grant still refuses the phone and why `tests/security/tests/no_phone_released.rs` stays as it is.

A details view hides at once when the job was cancelled before anyone opened it. Otherwise a business could pay nothing in the end and still collect the contact.

## Refunds

| # | Ruling | Why |
|---|---|---|
| R9 | One button, "I couldn't reach them", once, at any hour, within 72 hours of the release, and only after the details were shown. The customer is asked at once and their newest answer counts. At 96 hours the fee is refunded unless the customer said YES, DONE or PROBLEM, or the business pressed "We've talked" | Counting tries punished honest people: three calls from a truck, logged that night, counted as one. Laftly no longer sees the calls, so it asks the customer |
| R10 | A cancel is judged only within 72 hours of the release, or later if "I couldn't reach them" was pressed in time. Details never shown: refund at once, unless held. Shown: ask the customer, and refund 24 hours later unless they say YES or the business pressed "We've talked" | An automatic refund on a quick cancel would pay for "cancel on Laftly and I'll knock some off" |
| R11 | A refund is held for the owner only when it would be the third or later in 90 days **and** refunds exceed 25% of paid introductions. The business is told at once. After 7 days undecided, it is paid | A busy, honest business gets a few refunds. The share, not the count, shows a problem |

- A day-3 NO after "We've talked" reopens the job with no no-show and no refund, and is listed for the owner: the two people disagree, and nobody at Laftly can tell who is right by rule.
- Every FEE-054 refund counts toward R11, cancels included. The cap wins over "at once".
- Opening the details does not stop the 24-hour reminder. Only pressing a button does.
- Refunded introductions still count as paid introductions in the 25%.

## Businesses signing in

| # | Ruling | Why |
|---|---|---|
| R5 | A business member with only an emailed code can quote, but can't see contact details or press Confirm | A stolen mailbox must not open a customer's address |
| R6 | A second step is offered right after the BIZ-002 identity check or an accepted invite, and counts at once in that session: passkey, authenticator app, or a text code to the person's own mobile. The text code needs no consent to job texts | Today sign-in codes skip the main phone and need text consent (`app/businesses/src/sign_in_lines.rs:52`), so a new business would have none that counts |
| R7 | Confirm, a $0 Confirm and the auto-confirm opt-in are refused, with nothing charged, for a person with no second step that counts. The last second step can't be removed | Nobody may be charged for details they couldn't open that minute |
| R8 | The proof for contact details lasts 12 hours, per session. An emailed code never counts | It is a re-check, not a lockout: with a passkey it is one touch. 72 hours was refused |

- An invite counts at once only when the inviter's own second step counts. Otherwise a stolen mailbox could invite itself in.
- An owner who lost every second step repeats the identity check by text to the record phone or by letter, never by email. Warning texts were refused, because TXT-037 bars them.
- The proof check runs before the "shown" note is written. A redirect is not a showing.

## Customer accounts

| # | Ruling | Why |
|---|---|---|
| R4 | No authenticator app and no passkey for customers at launch. Two-step is a phone code plus an email code. Two recovery codes are shown once | People have a phone and an email. If an authenticator is added later, a full check must then need the app or a recovery code, or a stolen unlocked phone could remove it |
| R12 | An account may start a request at any time. It needs a proven phone and a proven email, and a texted code to that phone passed in that session within 12 hours. News is by email only. Its pick code is never emailed | Its email alone must never lead to a home address. And the texting campaign has one way in: the customer texts Laftly |
| R13 | Nobody at Laftly can unlock an account. A two-step customer who loses everything makes a new one. "This is my number now" frees a number after 72 hours and never opens the old account. After 90 days without use, a phone code alone opens nothing | A person who can be talked into unlocking an account will be. Phone numbers get passed on |
| R15 | Download: a full check gives full values; an only contact's fresh code gives a copy with contact details hidden. Delete: at once after a full check or an only contact's fresh code; otherwise one fresh code starts a 72-hour wait that any proven email can cancel | Everyone can get and delete their data, and a thief with one code can't wipe an account quietly |
| R22 | Saved places have fixed names: Home, Second home, A place I rent out, Family member's home, Other | A typed name can hold personal details |

- Security notices are by email only. With no other proven email to warn, there is no waiting change.
- The save offer sits below the quotes. No account is ever needed to pick.
- Saving a request stores only the contact its code proved, not the other one on file.
- Turning texts off needs a texted code to that phone in that session. Without that, an email thief could turn texts off to move the pick code to the mailbox.
- Addresses are compared inside `privacy`. No page or other module sees two addresses to compare.
- The freeze link works even while accounts are switched off.
- A closed account's requests leave a marker, so the next holder of the number can't list them on `/h`.

## The attacks the tests must show failing

T1062 has one named case for each of ATT-1 to ATT-5.

| ID | Attack | What stops it |
|---|---|---|
| ATT-1 | Someone who controls only the email signs in, turns texts off, starts a request at the saved home address and picks a business they run | R12, and the texted code before texts can go off |
| ATT-2 | Someone who controls only the phone uses the guest page `/h` to read, copy or delete saved requests | `/h` lists, copies and deletes only requests not in an account |
| ATT-3 | The new holder of an old number signs in and reads the last holder's requests | R13: after 90 days a phone code alone opens nothing. With an email on file both codes are needed; a phone-only account with no open request is closed and the person starts fresh |
| ATT-4 | Someone with a few minutes on an unlocked phone makes an account on it and locks the owner of the number out for good | The number release in R13. An extra warning text was refused: notices are email only, and the code already reached that phone |
| ATT-5 | Saving a request with one code opens an account that has two-step on | Only T1053 makes a session. With two-step on it is incomplete, the join waits for the second proof, and a frozen account refuses |
| ATT-6 | A new business pays, then can't open the details | R6 and R7 |
| ATT-7 | A stolen business mailbox presses "I've lost my sign-in method" and waits | The identity check by record phone or letter, never email |
| ATT-9 | A request started from an account joins, or names, somebody else's open request | `StartedHere` is built only for a new request. An open unsaved one gets "Open its link and save it first", with no number |
| ATT-10 | A stranger cancels a live pick code by asking for a sign-in code | A sign-in, join or release request never cancels a live code of another purpose, and sends nothing |
| ATT-11 | A business opens the details, then offers money off to cancel | R10, and the refund counts toward R11 |

Still open after all of this: someone holding an unlocked phone with both texts and email on it passes a full check; a business can keep a number it has seen; and someone who takes over a phone number can still pick by text.

## How it is built

| # | Ruling | Why |
|---|---|---|
| R16 | All tasks come after the account checkpoint, T127 | The stage order check refuses anything else. Nothing false reaches Twilio meanwhile: the campaign is registered only at Gate C |
| R17 | Accounts hold the war games: T1062 is in the `deps` of T136, T138 and T242 | The runner does one task at a time, so the order costs no time. Contact sharing comes first, and `accounts_open` false hides every account page |
| R18 | Two decisions, D-7705 and D-7706 | Contact sharing and the leak fixes are needed even if accounts are dropped |

- `freeze_release` uses up the `ReleaseProof` inside the claim's transaction, so the claim and the copy exist together or not at all.
- A rule, its template, its page, its document and its check change in one task. Otherwise a docs test turns red between two tasks.
- T1063, T1065, T1066 and T1067 only give older test fixtures a contact choice or a second step. They change no assertion.
- An existing test that turns red and that the task does not own is a PLAN GAP: name it in the report and stop.
- An account request writes the same `web_chat` consent record a web chat writes. Without one, intake sends no job card.
- No lawyer's sign-off is checked in code. Launch needs Twilio's written answer and the owner's recorded decision.
- The daily cap of 2 applies to sign-in **texts**, per phone and per address. A cap of 2 on every sign-in was refused: it would lock out someone who signs in by email on two devices.

Not built, on purpose: an owner screen for accounts, a typed place name, street-letter hints, customer passkeys, remembered browsers for customers, a browser check from an outside company, a second reminder at 48 hours.
