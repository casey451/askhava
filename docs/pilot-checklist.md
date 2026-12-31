# Before Laftly goes live: eight checks

**Rebuilt; the owner confirms it.** The first list of December 27, 2026 is lost. Check 8 is known from the notes; the other seven were written again on December 31 from what is left of them.

Each check is done or not done, with a date and where to see it. Its record is the row `GL-<n>` in `docs/compliance/evidence-register.md`. No lawyer and no paid tester is needed. These are checks by AI and by the owner, not a professional's opinion.

1. **Accounts.** The business accounts are open. Each has two-step sign-in, and its recovery codes are on paper. The phone and computer used for them lock themselves, are up to date and have disk encryption on, and the passwords are in a password manager.
2. **Vendors said yes.** Stripe has turned the account on for this kind of fee. Twilio has approved the texting registration. If Twilio hasn't, Laftly opens with the website and email only.
3. **One whole job works.** On the test site: a request, a quote, a pick, an accept, the 7% fee paid with a test card, the contact details shown, and a refund.
4. **A backup comes back.** One restore was done from start to finish, and the site worked on the restored copy. The record says how long it took and how much data was lost.
5. **Nothing serious is open.** The last audit and the last war-games round have no open critical or high problem, and the leak check is clean.
6. **An alert reaches the owner's phone.** A test alert arrived.
7. **The owner clicked through it.** The owner went through the site as a customer and as a business, and signed the release record.
8. **The owner can stop it.** "Pause new requests" was pressed on the live site. The website and a text both said so honestly, and turning it off worked.

Checks 1 to 5 and 7 come before the owner is asked to go live. Checks 6 and 8 are done on the live site, before the first customer.

Three things stay with the owner alone: entering the live keys, pressing Deploy and saying "go live". The first live charge needs its own yes.
