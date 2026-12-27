# Accounts and contact sharing: the exact words on each screen

**Not built yet.** Planned under D-7705 (contact sharing: screen P, the won-job page M6 and the guest page `/h`) and D-7706 (everything else). These are the final words: a task that serves a screen uses them as written, and a wrong word is a plan change, not a worker's edit. The rules are in `docs/spec/`, the reasons in [rulings.md](rulings.md) and the task list in [README.md](README.md). Accounts are in English at launch. All names, numbers and addresses here are fake.

## How to read this page

`[ ]` button, `( )` choice, `{ }` tick box, `_ _` link. One column, one main button, 48 px targets, classes of `base.html`. Errors start "Error: " (A11Y-030). No customer page holds a full saved phone, email or address (PRIV-037). `<Business>`, `<n>`, `<number>` and `<link>` are filled in. Signed out, a GET goes to sign-in; a POST shows sign-in with "Please sign in again. Nothing was changed."

## P. Pick

On the quote page. The two choices sit on the code page, in the field `reach`; the share box sits on the review page.
> { } Share my first name, the job address, my photos and one way to reach me with <Business>, or my backup, once they accept.  
> **How should they reach you?**  
> ( ) By phone. We give them the number you used for this request. They can call or text you.  
> ( ) By email. We give them the address you type below, not your phone number.  
> Email address  
> Only the business you pick gets your contact info.

Errors: "Tick the box to share your details." / "Pick phone or email." / "Enter an email address, like name@example.com."

## A. Offer

Below the quotes, when there is a quote, the request isn't saved and `accounts_open` is true:
> **Keep this request**  
> Save it to a free account, and you can find it without this link. You don't need an account to pick a business.  
> [Save this request]

## B. Save it
> **Let's make sure it's you**  
> We'll send a code to the phone or email you used for this request.  
> { } Save my name and this job's address for next time.  
> We keep your account until you delete it, or 18 months after you last use it. You must be 18 or older. _Privacy_  
> [Send me a code]

Code screen, used everywhere:
> **Enter your code**  
> Type or paste the 6-digit code we sent. It works for 10 minutes.  
> 6-digit code  
> [Continue]  
> We never call or text to ask for this code.  
> Nothing after 2 minutes?  
> [Send a new code]  
> [Call me with the code instead] (only when the code goes to a phone)

Then, for someone who came by phone:
> **Add a second way to sign in**  
> If you lose your phone, you can use your email. With only a phone number, you can't get back in after 3 months without use, because numbers get passed on.  
> Email address  
> [Add email]  
> [Skip for now]  
> Anyone who reads your texts or this email can sign in.

For someone who came by email, the same screen reads: "If you can't open your email, you can use your phone. You'll also need a mobile number to send a request from your account." with "Mobile number" and [Add mobile number].

> **Your request is saved**  
> We didn't add you to a mailing list.  
> [See my requests]

Already saved elsewhere: "This request is already saved."

## C. Sign in
> **Sign in**  
> Your mobile number or email  
> { } I share this phone or computer. Sign me out when I close the browser, or after 12 hours.  
> [Send me a code]  
> Never saved a request? Use the link we sent you.  
> No account needed for quotes. _Start a request_  
> _Make an account_  
> _I can't get my codes_

The code screen then adds:
> If that's on an account, a code is on its way.  
> No code? There may be no account for that number or email.

Second proof ("phone" if they signed in by email):
> **One more code**  
> Enter the code we sent to the email on your account. You have 10 minutes.  
> _Use a recovery code_

> **Make an account**  
> Email address  
> We keep your account until you delete it, or 18 months after you last use it. You must be 18 or older. _Privacy_  
> [Send me a code]

## D. Account home
> **Your requests**  
> [New request]  
> **Open**  
> **Past**  
> _Your details_  
> _Sign-in and safety_  
> [Sign out]

Each request is a card: trade; "Request 1042, asked December 3"; their own words (60 characters); each quote in arrival order ("Blue Door Painting, $560 to $760"); a status line; and "See request 1042" ("See quotes for request 1042", "Finish request 1042") until the quote page ends (PICK-011).

| Status | Line |
|---|---|
| Intake | Not sent yet. We still have a few questions. |
| Intake, by text | Not sent yet. Answer our last text to finish it. |
| Open, NoQuotesYet | Sent to 4 businesses. No quotes yet. |
| QuotesReady | 3 quotes in. |
| AwaitingConfirm, PaymentPending | You picked Blue Door Painting. We're waiting for them to accept. |
| Connected, phone | Blue Door Painting accepted. They have your phone number. Their number: 928-555-0100. |
| Connected, email | Blue Door Painting accepted. They have your email address. Their number: 928-555-0100. |
| Done | Done. You picked Blue Door Painting. |
| Closed, ClosedEarly, Cancelled | Closed. |
| NotCovered | We don't cover this kind of work yet, so it wasn't sent. |

"Their number" shows only when the business has one on file. After a phone-only account was closed: "Nothing is saved under this number now. Accounts with only a phone number can't be opened after 3 months without use."

Empty: "No requests here yet. To add one you made, open its link and press \"Save this request\"."

## E. New request
> **What do you need done?**  
> Tell us what and where in the house. Leave out names, phone numbers and addresses.  
> **Where is the job?**  
> ( ) Home, ZIP 86403, saved December 3  
> ( ) A different address  
> [Continue]  
> We'll email news about this request to the email on your account. To get texts instead, start your request by texting us.  
> We'll ask a few questions about the job next. Only the business you pick gets your contact info.

The 911 line sits above the box (WEB-009). A lone saved place is preselected. Errors:
> Tell us what you need done.  
> Tell us a little more, in at least 3 words.  
> Pick where the job is.  
> You have an unfinished request. Finish request 1042 first.  
> Request 1042 is still open at another address, so we can't start this one yet. If you close 1042, you lose its quotes.  
> Request 1042 is still open. Text us about another job, or wait until it's done.  
> You have an open request that isn't saved here. Open its link and save it first.  
> You've sent a lot of requests this hour. Try again in an hour.

## E0. Phone or email missing

Missing phone or email:
> **Add your mobile number first** (or **Add your email first**)  
> We'll send you a code to check it. We need both to send a request from your account.

Before sending, if no phone code was passed in the last 12 hours: "**Let's make sure it's you** We'll text a code to the number ending in 0142." then the code screen.

## F. A different address
> **Where is the job?**  
> First name  
> Street address  
> Apartment or unit (optional)  
> ZIP code  
> What is this place? ( ) Home ( ) Second home ( ) A place I rent out ( ) Family member's home ( ) Other  
> { } Save this address for next time  
> [Continue]

First name shows if none is saved. Errors: "Enter your first name." / "Enter the street address, like 12 Example Way." / "Enter a 5-digit ZIP code." / "We're not in 90210 yet. Nothing was sent."

## G. Your details
> **Your details**  
> Name: Jo. _Change name_  
> Phone: number ending in 0142. _Change phone_  
> Email: starting with j, at example.com. _Change email_  
> Home, ZIP 86403, saved December 3. Moved? _Replace Home_ [Remove Home]  
> _Add an address_  
> We hide most of this, even from you, in case someone else gets in.  
> Texts are on. [Turn texts off] (asks for a texted code first if none was passed in the last 12 hours)

Messages: "Saved." / "You can save 5 addresses. Remove one first."

## H. Sign-in and safety
> **Sign-in and safety**  
> **Two-step sign-in**  
> Off. With it on, we ask for two codes, so a thief would need both.  
> [Turn on two-step]  
> On. [Turn off two-step] [Make new recovery codes]  
> **Where you're signed in**  
> This device: Android, Chrome, today  
> iPad, Safari, last used December 12. [Sign out this iPad]  
> [Sign out everywhere else]  
> [Download my data]  
> [Delete my account]

> **Delete your account?**  
> We'll erase your name, email, addresses and photos, and close requests no business has accepted.  
> If a complaint or payment dispute is open, we keep what it needs until it ends.  
> We stop showing your details to a business you picked. It may have written them down.  
> Requests you didn't save aren't deleted here.  
> We keep job descriptions, without your name, for 3 years.  
> We keep your phone number, locked, for 5 years only as proof of your texting permission and opt-out. (shown only if such a record exists)  
> [Send me a code to delete]  
> _Keep my account_

With one code on an account that has two contacts: "**Your account will be deleted in 3 days** We've emailed the address on your account. Sign in to cancel."

## I. Two-step
> **Check it's you first**  
> We'll send one code to your phone and one to your email. You have 10 minutes for both.

> **Save these two codes**  
> If you lose your phone or your email, you'll need one to sign in. Nobody at Laftly can sign you in without it.  
> Write them down now. We show them only once.  
> [I've written them down]

> **Two-step is on**

Other lines: "Add a second way to sign in first." / "Recovery code" / "That recovery code didn't work. Check it, or use your other one." / "That took over 10 minutes. Nothing was changed."

Name, phone, email and address changes reuse the fields of B and F with [Save].

## J. Getting back in
> **I can't get my codes**  
> Same number, new phone? Sign in as usual.  
> [I have a new number]  
> [I can't open my email]  
> [I have a recovery code]  
> [This is my number, but I can't get into its account]  
> [Delete the account]  
> [I have none of these]

> **Your new number starts in 3 days**  
> We wait to keep you safe. We've emailed the address on your account.  
> [Cancel this change]

> **This number will be freed in 3 days**  
> Then you can make your own account with it. You won't see the old account.

> **You'll need a new account**  
> We can't open the old one without a code. Any link you still have to a request works.  
> To use the same mobile number, free it from the old account first. That takes 3 days.  
> [This is my number, but I can't get into its account]  
> [Make a new account]

From the "new sign-in" email:
> **Was this sign-in you?**  
> If someone you share this account with signed in, ignore this.  
> If it wasn't you, press the button. We'll sign out every device and block changes for 3 days. Your quotes and picks keep working.  
> [This wasn't me]

> **Every device is signed out**  
> Nobody can change your account for 3 days.

## K. Shared errors
> That code didn't work. Check it, or ask for a new one.  
> Too many tries. Wait 15 minutes, then ask for a new code.  
> You've asked for too many codes today. Try again tomorrow.  
> We can't send codes right now. Nothing was changed. Try again later.  
> Enter a mobile number, like 928-555-0100, or an email, like name@example.com.  
> Enter an email address, like name@example.com.  
> We couldn't save this request. Your link to it still works.

## M. Business

M1, after the identity check or an accepted invite:
> **Set up two-step sign-in**  
> When you win a job, you see a customer's address and phone or email. Two steps keep them safe. You need this before you can accept a job.  
> [Use my fingerprint, face or screen lock]  
> [Use an authenticator app]  
> [Text me a code]  
> If you add this later, it can take 3 days to start working.  
> _Not now_

Failure: "That didn't work, and nothing was changed. Try again, or pick another way."

M2, `/b/security`:
> **Sign-in methods**  
> Fingerprint, face or screen lock, added December 3. [Remove]  
> Text codes to the mobile ending in 0142. [Remove]  
> [Add a method] [Make new recovery codes]  
> You need at least one. Add another before you remove this.  
> This method starts working on December 6. We wait 3 days because it was added with an emailed code.  
> _I've lost my sign-in method_

Lost method: "**We'll check it's your business again** We'll text a code to the phone on your state record, or mail a letter. We can't do this by email."

M3, team page: "Two-step is on." / "No second step yet, so they can't see contact details or accept jobs."

M4, new device or step-up:
> **One more step**  
> Use the second step you set up.

A person with none, on a won job:
> To see contact details, set up a second step first. You can still quote.  
> _Set up a second step_

M5, at Confirm with none: "**Set up your second step first.** You haven't been charged." _Set up a second step_ With one still waiting: "Your second step starts working on December 6, so you can't accept this job yet. You haven't been charged. A teammate with two-step on can."

M6, won job:
> [Show contact details]  
> Jo, 12 Example Way, ZIP 86403. Call or text: (the number as a link) or Email: (the address as a link)  
> Use these only for this job. We hide them here after 90 days. We ask for your second step again after 12 hours.  
> Press "We've talked" only after you've spoken. It ends this refund and can't be undone.  
> [We've talked] [I couldn't reach them]  
> Open the contact details and try them first.  
> You told us on December 3 at 4:10 p.m. that you couldn't reach them. We've asked the customer. If they don't say you talked, the fee is refunded 96 hours after the job was released.  
> It's been more than 72 hours since this job was released, so this can't be recorded.  
> These details are no longer shown.

Sign-up asks every business: "**Phone number for customers** A customer who picks you gets this number."

## Guest page `/h`

 "We hide your job address here to keep it safe." / "Saved requests are in your account." / with accounts switched off, "To copy or delete saved requests, write to us at laftly.com/help."

Authenticator setup (businesses only) reuses the words of `owner_new_authenticator.html`. The fingerprint button is `hidden` without JavaScript.

## Messages

The rules hold these words; they are repeated here so one page shows them all. If they differ, `docs/spec/` wins.

**Sentence S**, in every text that lists quotes (PICK-031, PICK-046, TXT-031):

> Picking shares your first name, job address, photos and this phone number with that business once it accepts. To share an email instead, use your link.

While `share_phone` is off, those texts carry no "YES" line and no sentence S, and end (PICK-058):

> To pick, open your quote page: <link>

**The business accepted** (TXT-027), phone chosen:

> Laftly: <Business> accepted request <n>. They have your number and will call or text you. Their number: <number>. Ask for the price and any changes in writing before work starts. Don't pay in full up front.

Email chosen: the second sentence is "They'll email you at the address you chose." With no business number on file, "Their number: <number>." is left out.

**Have you talked?** (TXT-030), to the customer after "I couldn't reach them":

> Laftly: <Business> says they couldn't reach you about request <n>. Their number: <number>. Have you talked with them yet? Reply YES or NO.

A NO is answered:

> Laftly: Thanks. You can call or text <Business> at <number>. If you talk with them, reply YES.

With no number on file, "Their number: <number>." is left out and a NO is answered:

> Laftly: Thanks. We've noted it. If you talk with them, reply YES.

**After a cancel** (TXT-047), only when FEE-054 needs the answer:

> Laftly: Request <n> is closed. Had you already talked with <Business>? Reply YES or NO.

**Reminder to the business** (TXT-026), once, 24 hours after the release:

> Laftly: Job <n>: have you reached the customer? Tell us on the job page. If you can't reach them, press 'I couldn't reach them' within 72 hours of the release, or the fee can't be refunded.

**Held refund**, email to the business (FEE-055):

> The Laftly owner is checking this refund. You'll have an answer within 7 days.

**What does this cost?** (CON-034):

> Laftly: It's free for you. You pay the business you hire directly for the work. How Laftly is paid: laftly.com/terms

**Once in each of the homeowner terms, the privacy policy and the SMS terms** (WORD-033), and on no other customer page:

> Businesses pay Laftly when a customer picks them. You pay Laftly nothing.
