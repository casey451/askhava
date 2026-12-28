# Accounts and contact sharing: start here

**Nothing here is built.** This folder is the build spec for two planned changes, written on December 27, 2026. All 40 tasks are queued in `kit/tasks.json` in stage 6, after the owner's account checkpoint (T127). The build is paused, and only the owner restarts it. What exists today is in [status.md](../status.md).

## What is being built

1. **Contact sharing.** When a customer picks a business and it accepts and pays, the business gets one real way to reach them: the phone number they used, or an email they type. Today the business gets a masked call line instead. Refunds stop depending on call records, and several places that showed or kept too much are closed.
2. **Sign-in and accounts.** A customer may save a request to a free account, find it again without its link, and start a new request from saved details. An account is never needed. Business people get a real second sign-in step, and need it before they can accept a job or see a customer's details.

## The two decisions

| Decision | Covers | Tasks | Migrations |
|---|---|---|---|
| D-7705 | Contact sharing, the new refund rules and the leak fixes | T1031 to T1044, T1063, T1064, T1066, T1068 to T1070 | 0294, 0295 |
| D-7706 | Sign-in methods and customer accounts | T1045 to T1062, T1065, T1067 | 0296 to 0301 |

D-7705 is needed even if accounts are dropped. Both are in `docs/decisions.md`. D-7705 reverses D-7659, which kept the phone number from every business.

## The files here

| File | What it holds | Who reads it |
|---|---|---|
| [tables.md](tables.md) | Tables, columns, functions, settings and limits | A task that adds or reads one |
| [screens.md](screens.md) | The exact words of every page and message | A task that serves a page or sends a message |
| [rulings.md](rulings.md) | What was decided and why, and the attacks to stop | Anyone about to change something that looks odd |

## How a worker uses this folder

1. Start from your own prompt, `kit/prompts/T####.md`. It holds your goal, files, rules and tests. It wins over this folder on what your task does.
2. Open only the file your prompt lists. Use the names, numbers and words in it as written.
3. The rules in `docs/spec/` win over every page here. If they disagree, say so in your report.
4. Where a goal says "data.md section 2" or "auth.md section 2", read [tables.md](tables.md). Where it says "section 8" or names a screen by letter, read [screens.md](screens.md).
5. An existing test that turns red and isn't in your file list is a PLAN GAP. Name it and stop; don't edit it.
6. [tables.md](tables.md) ends with two points settled late in planning. Read them if one names your task.
7. When your task is done, take "not built yet" off the rows and lines it made true. This folder changes only by a plan change.

## Build order

The labels F1 to F40 are the names used while this was planned; the task number is the one that counts. The order below respects every dependency inside the list. Tasks outside it (T127, T939 and so on) must be done first too. The runner picks its own order from `deps`, so it may differ where two tasks don't depend on each other.

### Contact sharing (D-7705)

| Order | Task | Label | What it does | Depends on |
|---|---|---|---|---|
| 1 | T1070 | F40 | The two switches: sharing phone numbers (on) and accounts (off) | T127, T298, T958 |
| 2 | T1031 | F1 | A sealed copy of exactly what a business was given, bound to its pick | T127, T947, T1004 |
| 3 | T1032 | F2 | The pick page asks "phone or email" and stores the answer; reach notes and held refunds get tables | T1031, T943, T960, T961, T1070 |
| 4 | T1035 | F5 | Text picks and backup picks carry a contact choice too | T1032, T575, T576 |
| 5 | T1036 | F6 | The new refund rules as plain functions, and the counts behind a held refund | T127 |
| 6 | T1063 | F33 | Tests only: older server tests store a contact choice | T1032, T1035 |
| 7 | T1066 | F34 | Tests only: older integration tests store a contact choice | T1032, T1035 |
| 8 | T1033 | F3 | Paying for the pick and making the copy succeed or fail together | T1031, T1032, T1063, T1066, T1035 |
| 9 | T1064 | F35 | No pick opens a masked line any more | T1033, T960, T961 |
| 10 | T1034 | F4 | The business page reads only the copy, hidden at 90 days, on a refund or on an early cancel | T1033, T1064 |
| 11 | T1037 | F7 | The won-job page: show the contact, "We've talked", "I couldn't reach them" | T1034, T1036, T731 |
| 12 | T1038 | F8 | The 24-hour reminder, the 96-hour decision and held refunds | T1035, T1037, T1029 |
| 13 | T1039 | F9 | The "accepted" text with the business's number; the customer's YES and NO are read | T1038, T575 |
| 14 | T1040 | F10 | Customer pages and texts say "Free for you." and the new sharing line | T1039, T992 |
| 15 | T1041 | F11 | Business pages and sign-up say how customers are reached and when a fee comes back | T1038, T569, T735, T981 |
| 16 | T1042 | F12 | Legal drafts, their checks and the account checklist match the new sharing | T1040, T1041, T133 |
| 17 | T1043 | F13 | A new request on a number starts without the last one's address and details | T1034, T948 |
| 18 | T1044 | F14 | The guest page shows no street address, and a data copy needs its own code | T1043, T939, T946, T962 |
| 19 | T1068 | F38 | Nine rules drop the earlier wording they quote until the pages change | T1042 |
| 20 | T1069 | F39 | The owner can refund or refuse a held refund | T1038, T984, T634, T981 |

### Sign-in and accounts (D-7706)

| Order | Task | Label | What it does | Depends on |
|---|---|---|---|---|
| 21 | T1045 | F15 | Shared passkey, authenticator and recovery-code functions | T1031, T1032 |
| 22 | T1046 | F16 | A fresh second step before a customer's details show | T1037, T1045, T382 |
| 23 | T1047 | F17 | An account's sealed name, phone, email and places | T1046 |
| 24 | T1048 | F18 | Security emails, each with "This wasn't me" | T1047 |
| 25 | T1049 | F19 | The business page to add and remove sign-in methods | T1048, T382 |
| 26 | T1052 | F22 | The account record and the list of requests in it | T1049 |
| 27 | T1053 | F23 | Account sessions, the full check and the on and off switch | T1052, T1070 |
| 28 | T1054 | F24 | Sign-in and sign-up pages, and the code limits | T1053, T939 |
| 29 | T1055 | F25 | "Save this request" and the offer below the quotes | T1040, T1054, T944 |
| 30 | T1056 | F26 | "Your requests": the account home | T1055 |
| 31 | T1057 | F27 | A request can be started from an account | T1043, T1052, T825, T950 |
| 32 | T1058 | F28 | The pages for that new request | T1056, T1057, T635 |
| 33 | T1059 | F29 | "Your details" and "Sign-in and safety" | T1056 |
| 34 | T1060 | F30 | Changing a phone or email, freeing a number, and the freeze link | T1059 |
| 35 | T1061 | F31 | Download and delete an account; `/h` leaves saved requests alone | T1044, T1060, T946 |
| 36 | T1065 | F36 | Tests only: members who press Confirm in Rust tests get a second step | T1049, T1064, T1066 |
| 37 | T1067 | F37 | Tests only: the same for the browser journeys | T1049, T1064, T960 |
| 38 | T1050 | F20 | The second step offered at sign-up; Confirm refused, uncharged, without one | T1049, T569, T991, T1065, T1067, T1041 |
| 39 | T1051 | F21 | Businesses sign in and step up with their methods | T1050 |
| 40 | T1062 | F32 | The "My requests" link, the account journey, the attack tests and the policy text | T1042, T1051, T1058, T1061 |

The test site run (T136), the scan (T138) and the pre-war-games review (T242) wait for T1044, T1062, T1068 and T1069.

## Postponed

| What | Build it when |
|---|---|
| The 18-month clock and its two warning emails (first sentence of PRIV-036) | It must merge within 12 months of the first live account. R-53 in the [risk register](../risk-register.md) holds the date |
| An address per job, so two requests at two addresses can be open at once | The refusal shows 10 times in a month, or at the first complaint |
| A customer authenticator app or passkeys, and a passkey library upgrade for stronger signature types | The first customer asks, or the upgrade is out |
| Sharing both phone and email, as the customer's own extra tick | The owner asks, or businesses press "I couldn't reach them" on more than 15% of released picks in the pilot |
| A weekly line for the owner: refunds, dollars and held refunds | The first refund is held |
| Checking whether a phone number has a new holder | Reviewed within 90 days of launch |
| A mailing-list box on "Your details" | The policy allows marketing email and a lawyer has seen it |
| A look check of the account pages after the site redesign | The redesign's own plan change |
| Account pages in Spanish | The owner asks. Accounts are in English at launch |
| Removing the unused masked-line code and its rules | After 90 days live, with Twilio's yes on file |
| A paid outside security test and one paid lawyer's review of all of `docs/legal/` | Both before accounts are switched on live, and in any case before a second service area, 200 requests or the end of the pilot, whichever is first (D-7707) |

## What blocks launch, but not building

- Twilio's written answer to the corrected question (`docs/handoff/Twilio_question.md`), on file. If it refuses number sharing or isn't a clear yes, `share_phone` is set to false.
- The owner's recorded decision on sharing numbers that were given for texting, with a lawyer's view if he wants one.
- The new privacy policy, terms and SMS terms live before the texting campaign is registered.
- Every D-7705 task merged, even if accounts are switched off with `accounts_open`.
- `accounts_open` stays off, as it is unless someone turns it on. A small local pilot may start that way without an outside security test or a lawyer's review (D-7707). Accounts are switched on live only when the tester's report, with its serious findings fixed and retested, and the lawyer's written review are on file.
- R-53 filled in with its date.

A separate change moved T511 from T514's `deps` to T143's. Without it, two tasks waited for each other and the build would have stopped.
