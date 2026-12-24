# Plan change, ready to file: website wording is fixed in meaning, not in words

Prepared December 22, 2026 from the website mock-up (`scratchpad/site3`, PLAN.md sections 25 to 27).
Owner's decision, same day: "if that's the rule, then get rid of that rule. I want all of the copy ... to be at least a 10 out of 10."
Nothing in the repo was edited to write this. Line numbers are on `origin/main` at `d47cac25`.

## 1. The new rule

**On the website, a requirement fixes what a sentence must say, not its words.** A website line may be rewritten whenever the new line keeps every fact, fee, amount, condition, time limit and legal point of the old one, and passes the copy checks.

**Never lost, whatever the wording:**
- that Laftly is not a contractor and does not perform, bid on or supervise work, and that the homeowner hires the business directly;
- what Laftly is (a quote-request service) and who pays (the picked business, a set introduction fee; the homeowner nothing);
- every dollar amount, fee tier and cap; every time limit (24 hours, 4 business hours, 60 minutes, 72 hours, 3 hours apart, 90 days, 180 days, 2 days, 4 days, 30 minutes);
- every condition that costs or saves someone money (when the fee is owed, when it is refunded, what a missed window means);
- the privacy promises (the phone number is never given to a business; first name and address go only to the picked business, after it confirms);
- no promise of quotes, of a time, or of coverage; no ranking, rating or recommending.

**Outside this change (stay word for word):** text-message consent and opt-out wording and every text or email template (CON-*, TXT-*), the Terms and Privacy Policy documents themselves, and the quote page and portal lines that a rule fixes for a legal reason, until the lawyer has seen their new wording.

**How a line is checked after the change:** each requirement lists its *points* (facts that must be present). A test checks the points (amounts, limits, key terms), not the sentence. A line marked "lawyer to confirm" keeps its old words in production until that sign-off is recorded in `docs/decisions.md`.

## 2. Where exact website words are enforced today

| Kind | Path and line (origin/main) | What it pins |
|---|---|---|
| Spec | `docs/spec/wording.md:6` | WORD-002: the not-a-contractor statement, long, short and business forms |
| Spec | `docs/spec/wording.md:9` | WORD-005: "Every eligible quote shown, in the order received." |
| Spec | `docs/spec/wording.md:11` | WORD-007: "Your number is never shared" with "Your first name and address go only to the business you pick." |
| Spec | `docs/spec/wording.md:21` | WORD-017: "You quote once. No bidding rounds, no paid placement." and "Every card says how many businesses got it." |
| Spec | `docs/spec/wording.md:22` | WORD-018: "Laftly never gives your number to any business. If a business asks for it on the call, that's your choice." |
| Spec | `docs/spec/wording.md:27` | WORD-023: "a quote-request service; the business the homeowner chooses pays Laftly a set introduction fee" |
| Spec | `docs/spec/wording.md:33` | WORD-029: the copy panel, and the "fixed" marker that exempts a verbatim line from the copy checks |
| Spec | `docs/spec/website.md:9` | WEB-005: the launch-offer sentence |
| Spec | `docs/spec/website.md:12` | WEB-008: the help answer ("The Laftly owner reads HELP messages and flagged messages ...") |
| Spec | `docs/spec/website.md:25` | WEB-021: the "Who runs Laftly" block |
| Spec | `docs/spec/website.md:26` | WEB-022: the same facts on home and help |
| Spec | `docs/spec/website.md:28` | WEB-024: "Job requests and picks come by email ..." |
| Spec | `docs/spec/website.md:30` | WEB-026: the fee sentence "(... by quote size). You pay Laftly nothing." |
| Spec | `docs/spec/businesses.md:34` | BIZ-030: the sign-up summary of fees, refunds and card use |
| Spec | `docs/spec/consent.md:7` | CON-003: the free line ("Free for you. The business you pick pays Laftly a set introduction fee.") |
| Copy source | `docs/copy/site-copy.md:31`, `:60`, `:66`, `:72`, `:86`, `:95` | the approved site copy blocks, several marked "fixed" |
| Templates | `app/site/templates/site_layout.html:30-31` | `data-fixed="WEB-004"`, `data-fixed="WORD-002"` (footer) |
| Templates | `app/site/templates/home.html:37`, `:46`, `:100`, `:103`, `:110`, `:124`, `:141`, `:144` | CON-003 free line, WORD-007, WORD-023 with WEB-026, WORD-017, WEB-005, WEB-021, WEB-022 |
| Templates | `app/site/templates/how_it_works.html:30` | `data-fixed="WEB-026"` |
| Templates | `app/site/templates/business.html:15-16`, `:22`, `:24`, `:29-40`, `:56`, `:88`, `:105`, `:108` | WORD-017, WEB-024, BIZ-030 (twelve lines), WORD-002, WEB-005, WEB-020, WEB-021, WEB-025 |
| Templates | `app/site/templates/help.html:14-15`, `:23` | WEB-008, WEB-025 |
| Templates | `app/site/templates/services.html:19`, `:21` | WEB-015 |
| Templates | `app/site/templates/your_data.html:58` | WORD-018 |
| Script | `scripts/check_copy.py:8-9`, `:26`, `:248-255`, `:277-295` | a `data-fixed="<ID>"` element is exempt from the copy checks only if the requirement holds its text word for word |
| Script | `scripts/check_legal_docs.py:72`, `:177`, `:183`, `:209`, `:249` | WORD-023, WORD-017, WEB-005, WORD-007, CON-003 as exact strings |
| Test | `tests/docs/test_wording_statements.py:40-51`, `:53-72`, `:109-145` | WORD-002 and the other required lines "stand on the surface"; removal must fail |
| Test | `tests/docs/test_required_lines.py:61` | WORD-007, English and Spanish |
| Test | `tests/docs/test_wording_scan.py:421` | WORD-005 |
| Test | `tests/docs/test_terms_clauses.py:399` | WEB-026 in the homeowner terms |
| Test | `tests/docs/test_privacy_policy.py:292`, `:383` | WORD-007 in the privacy policy |
| Test | `tests/test_check_copy_templates.py:14` | WEB-005 |
| Test | `tests/test_trace_spec.py:215` | a sample of WORD-023 |
| Test (Rust) | `app/site/src/pages.rs:988-992`, `:1020-1033`, `:1052-1056`, `:1074-1080`, `:1154`, `:1287`, `:1298` | page tests assert the exact strings (label, "Get quotes", WEB-026, WORD-002, WEB-005, WEB-021, WEB-008, WORD-017) |
| Test (Rust) | `app/site/src/legal_pages.rs:469` | WORD-002 in the legal pages |
| Test (e2e) | `tests/e2e/site_pages.spec.ts:35`, `:69` | WEB-005, WEB-026 |
| Test (e2e) | `tests/e2e/site_help_pages.spec.ts:69` | WEB-008 |
| Test (a11y) | `tests/a11y/page_states.ts:541` | WORD-017 used to find the business page |
| Elsewhere (not website; listed so they are not changed by accident) | `app/portals/templates/quote_page.html:45`, `:52`, `:54`; `confirm_pay.html:34`; `why_charged.html:16`; `app/portals/src/feedback.rs:749`; `app/messaging/templates/en.json:90`, `:145`; `tests/integration/tests/quote_page.rs:164`; `tests/e2e/j1_full.ts:75`; `tests/e2e/j1_homeowner.spec.ts:304` | the same sentences on the quote page, portal, texts and emails |

This list was made with `git grep` for each sentence; a harness task should run the same search again before changing anything.

## 3. Each required line: old, new, why, and who must confirm

"Lawyer" means: a legal statement about what Laftly is, is not, charges or promises. Its new words go live only after sign-off.

| ID | Old line | New line (in the mock-up) | Why | Lawyer before launch? |
|---|---|---|---|---|
| WORD-002, long form (footer) | "Laftly is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly." | "Laftly is not a contractor and does not perform, bid on or supervise work. We pass your request to independent local businesses and show you their quotes, as they wrote them. You pick, and you hire the business directly." | First sentence kept: it is already as plain as it can be and carries the legal weight. The second said "quotes from businesses, as they wrote them" in a tangle; "pick" is the site's one word | **Yes** |
| WORD-002, business form (job card) | "Laftly is not a contractor. It passes along this request and the homeowner's choice. If the homeowner picks you, they hire you directly; Laftly doesn't direct, schedule, supervise or pay for the work." | "Laftly is not a contractor. It passes along this request and the homeowner's pick. If you're picked, the homeowner hires you directly. Laftly doesn't direct, schedule, supervise or pay for the work." | Semicolon split into two sentences; "pick" | **Yes** |
| WORD-023 | "Laftly is a quote-request service; the business you choose pays Laftly a set introduction fee." | On About it is inside the lede ("Laftly is a quote-request service. We started it for two reasons.") beside the cost block; on How it works it is joined to the fee line (see WEB-026). Round 17: the stand-alone sentence was cut from About because it repeated the cost block above it | Semicolon read as legal drafting; "pick" | **Yes** |
| WEB-026 | "The business you choose pays Laftly a set introduction fee ($25, $75 or $199, by quote size). You pay Laftly nothing." | "Laftly is a quote-request service, and it costs you nothing. The business you pick pays a set introduction fee: $25, $75 or $199, by job size." | Her answer first; one sentence instead of two back-to-back lines that both said the business pays; "job size" like every other page. The copy in the homeowner Terms is not changed by this | **Yes** |
| CON-003 (free line) | "Free for you. The business you pick pays Laftly a set introduction fee." | unchanged | Already good | No |
| WORD-007 | "Your number is never shared. Your first name and address go only to the business you pick." | unchanged | Already good | No |
| WORD-018 | "Laftly never gives your number to any business. If a business asks for it on the call, that's your choice." | Placed after the line that explains the call: "If the business asks for your number on that call, you can say no. Laftly never gives it to any business." | "The call" was explained only afterwards | **Yes** (privacy promise) |
| WORD-005 | "Every eligible quote shown, in the order received." and "#1 means first received, not first choice." | "You see every quote, in the order it came in. #1 means first received, not first choice. If a business can no longer take jobs on Laftly, its quote says "no longer available."" | No verb, and "eligible" unexplained (PICK-008 supplies the last sentence) | No |
| WORD-017 | "You quote once. No bidding rounds, no paid placement." / "Every card says how many businesses got it." | unchanged | Already good | No |
| WEB-005 | "Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens." | "Launch offer: your first confirmed pick is free, at any job size. To get it, join within 90 days of Laftly's launch, or within 90 days of your trade opening on Laftly. One per business." | "Win" is used nowhere else; two conditions took two reads. The 90 days are counted from launch, or from the day a trade the business signed up for is switched on (FEE-010, `docs/spec/fees.md:14`); one free first win per business (FEE-011). Not settled by the repo: on a national site "launch" could be read as each area's launch. **Round 16 choice: the page says "Laftly's launch" (the company's, once), the plainest reading of FEE-010, and cannot be read as longer than the rule allows. If the owner wants 90 days per area, change FEE-010 and this line together** | **Yes** (an offer with conditions) |
| WEB-008 | "The Laftly owner reads HELP messages and flagged messages, usually within 2 days, or within 24 hours if your job is urgent. Messages are not watched around the clock. In an emergency, call 911." | "Text HELP in your Laftly text thread, or send a message from the Help page. The owner reads it, usually within 2 days, or within 24 hours if your job is urgent. Any message our system flags as needing a person goes to the owner too. Messages aren't watched around the clock. In an emergency, call 911." (the Help page form is WEB-008's own) | Says what HELP is and what "flagged" means | No |
| WEB-021 (response times) | "Sign-up reviews are usually answered within 4 days, help and charge questions usually within 2 days, and this page shows when the owner is away." | "Need help? Send a message from the Help page. We usually answer help and billing questions within 2 days, and review a new sign-up within 4 days." | "Sign-up reviews" read as ratings. **The away notice is dropped: nothing on the page shows it.** Either build the notice or delete that clause from the rule | No |
| WEB-021 (who runs Laftly) | "Laftly is run by Laftly LLC, a Lake Havasu City business. Its owner lives in Havasu." and "The owner has a full-time day job." | "Laftly LLC is run by its owner. Ask for help, and that's who answers." | Owner, December 22: the site is national, with no place name in page copy; the coordinator removed the day-job sentence. The mailing address, state record and city licence stay where a written rule requires them (Help, the area page) | **Yes** (business identity disclosures) |
| WEB-024 | "Job requests and picks come by email. We don't text or call businesses." | unchanged | Already good | No |
| BIZ-030 (fee owed) | "It's an introduction fee, never a share of the job, and it doesn't depend on the work being done or paid for." | "When you confirm the pick, whether or not the job goes ahead. It's a set fee, never a share of the job." (under "When you owe it") | Says the hard fact plainly | **Yes** |
| BIZ-030 (confirm window) | "Picks must be confirmed within 4 business hours (8 a.m. to 8 p.m., every day), or within 60 minutes for an emergency job. If you check email only once or twice a day, add a backup address for someone who checks more often." | "4 business hours (8 a.m. to 8 p.m. where the job is, every day), or 60 minutes on an urgent job. The pick email gives the exact deadline. Miss it and the pick lapses: no fee, and the homeowner returns to their other quotes." and, under "How you get job requests", "Picks have a deadline. If you check email only once or twice a day, add a second address someone watches." | Adds what a miss means (JOB-013, PICK-046) and where the exact deadline is (PICK-037); "urgent" so the word "emergency" is kept for 911 | **Yes** |
| BIZ-030 (refund) | "Refund if you can't reach them." with PICK-021's "2 call attempts at least 3 hours apart, inside their window, within 72 hours." | "Call twice through the Laftly number for that job, at least 3 hours apart and within 72 hours of confirming. Call between 8 a.m. and 8 p.m. where the job is, or at any hour on an urgent job. If neither call reaches them, the fee comes back without you asking." | Says how to call when the number is never shared (CALL-001) and what the window is (PICK-018) | **Yes** |
| BIZ-030 (lede) | "Free to join. Pay only when you confirm a pick: $25 / $75 / $199 by job size." | Headline "See the job first. Pay only for a pick you confirm."; fee block "Free to join." with the three tiers beside it | The same point was made three ways on one page | No |
| Repo how-it-works page, step 1 | "Unless it's an emergency, you see the request before it goes out." | "You see the request before it goes out. If you don't change it within 30 minutes, it goes out as written. An urgent job goes out right away. Anything you add after is sent on." (its own visible note under step 1) | States INT-041 and INT-029 exactly | No |
| Repo how-it-works page, step 2 | "Each one has 24 hours to quote." | "A business that wants the job has 24 hours to quote." | The old line read as "quotes within a day" | No |
| Repo how-it-works page, step 3 | "Check their license and reviews, then choose." | "Each quote shows the business's license number when the work needs one, and links to its reviews when it has them. Laftly doesn't rank businesses, so check each one yourself." | The old line implied every business is licensed | No |
| Request button (`pages.rs:992`, `:1056`) | "Get quotes" | "Send my request" / "Start a request" | A button may not promise quotes | No |
| TXT-032 (a text, outside this change; listed because the site now differs) | "We'll text you when the first quote comes in." | site says "we text you if a quote comes in" | "When" promises a quote | **Yes**, with the other texts |

| FEE-015 fee note on the business page | (repo business page) ongoing services "counted at 4 months and capped at $75" | "Job size is the price on your quote, or the midpoint of a range. Ongoing work counts as four months, and its fee is never more than $75. A $150-a-month yard service counts as $600." | Two sentences instead of four; says what job size is measured on (FEE-003, FEE-005) | **Yes** |

| WORD-002, long form, on the business page only | (same as the footer above) | "Laftly is not a contractor and does not perform, bid on or supervise work. It passes each homeowner's request to independent local businesses. The homeowner sees each quote as the business wrote it, and picks one or none. A homeowner who picks one hires that business directly." | A business reader was being addressed as a homeowner ("your request", "You pick"); third person on that page | **Yes** |

### Also needed in the same change
- **Owner decisions, December 23, 2026 (round 23).**
  - **Garage doors are a launch service.** LIC-005 (`docs/spec/licensing.md`: "Garage doors and junk removal are off at launch") and the catalog's `launch_open: false` for `garage_doors` must change. The site now lists "Garage doors" among its services in both languages and makes no licence claim; the licence rule behind the category is being settled separately.
  - **About is about the business, not a person.** WEB-008 ("The Laftly owner reads HELP messages and flagged messages ...") and WEB-021 ("Its owner lives in ...", "The owner has a full-time day job") call for owner wording. The site now says "Laftly LLC runs Laftly. Homeowners pay it nothing. It never picks for you. And when you ask for help, a person answers." and "A person at Laftly reads it, usually within 2 days, or within 24 hours if your job is urgent." The facts kept: a person reads help messages; 2 days; 24 hours if urgent; not watched around the clock; 911. Dropped from the page with the owner wording: "and flagged messages" (it only made sense as "the owner also reads ..."); the rule may keep the fact, the page need not state it.
  - **Launch offer: each area gets its own 90 days (decided here under the owner's "ask Fable"; a money term, so it needs the rule changed before the page may say it).** FEE-010 today: "within the first 90 days after launch, or no later than 90 days after a category they signed up for is switched on". Proposed FEE-010: "within 90 days after Laftly opens in an area the business serves, or no later than 90 days after a category it signed up for is switched on there". Reason: with one company-wide launch date, a business in the tenth town could never earn the offer, which is neither fair nor what the offer is for. Same change in FEE-015 (card authorization text), WEB-005 and BIZ-030. **Page wording to use once the rule agrees:** "Launch offer: your first confirmed pick is free, at any job size. To get it, join within 90 days of Laftly opening in your area, or within 90 days of your trade opening there. One per business." Until then the page keeps "Laftly's launch", which is true for the first area under both readings.
  - **"After the job closes", in plain words.** FEE-013 makes a repeat pick free "until the 180-day contact purge", which PRIV-007 counts from the day the job closes; a job closes when the homeowner says it is done or the check-ins run out (JOB-015, JOB-026). Page: "If the same homeowner picks you again within 180 days of that job ending, there's no fee."
  - **What joining takes.** BIZ-002, BIZ-016, BIZ-027, BIZ-040: an email address, an identity code sent to the contact on the business's public record, a match against that record; activation is automatic unless something is flagged, and a flagged sign-up is decided within 4 days. Page: "To join, we confirm your business against its public record, with a code sent to the contact listed there. If it checks out, you're in right away. If it needs a second look, you hear within 4 days."
- **Round 22.** WORD-005 / PICK-008 line on the site: "If a business can no longer be picked, its quote says "no longer available."" WORD-017's second sentence ("Every card says how many businesses got it.") is no longer a sentence on the business page: the sample card shows "Sent to: 3 businesses" instead; keep the fact, drop the required words. Spanish "rank": the website says "no pone a un negocio por encima de otro"; "clasifica" in the quote page's fixed statement (PICK-041) and the Spanish Terms is for counsel and the native reviewer.
- **Round 21 wording now on the pages** (same facts as the rows above; these are the current words): headline "See the job first. Pay only when you're picked and confirm."; confirm window "4 hours by day. 60 minutes if urgent. The 4 hours count only from 8 a.m. to 8 p.m. where the job is. The 60 minutes, for a job the homeowner marked urgent, run day or night." (PICK-044); refund "If neither call reaches them, the refund is automatic." (FEE-022); "Free to join. No card needed until you confirm a pick." (FEE-036); help line "Any other message that needs a person goes to the owner too."; step 1 "Send it, change it, or leave it: after 30 minutes it goes out as written." (INT-041); Spanish "servicio para pedir cotizaciones" for "quote-request service".
- **Spanish terms (round 20).** One name for the fee everywhere in Spanish: **"tarifa (fija) por presentarle al cliente"**, replacing "tarifa de presentación", which in US Spanish reads as a filing fee (a business could think it pays to submit a quote). A job request is **"solicitud de cotización"**, never "solicitud de trabajo" (a job application). A pick is **"elección"**, defined once ("Llamamos “elección” al momento en que un propietario escoge su cotización."). "Open" in an area is **"disponible"**. These must be carried into the Spanish Terms, Privacy Policy, texts and emails by the native reviewer and the lawyer; the site's Spanish is still a draft.
- **What happens after a pick (round 20).** New on How it works and the home page: "The business you pick then has to confirm. If it doesn't in time, you're back to your other quotes." (PICK-019, JOB-013, PICK-046). New on the business page: "After you confirm, you call the homeowner through a number that hides theirs, or use an email they share." (PICK-018, CALL-001, CALL-002). No line says a number is given or shared.
- **"Urgent" (round 20).** The page now says how a job becomes urgent: the homeowner marks it ("a job you mark urgent"; "when the homeowner marked the job urgent"), from INT-006 (she answers "Today, it's urgent" and chooses emergency or regular).
- **Not changed, listed only:** every text-message consent and opt-out line (none is on these pages), the launch-offer terms (owner's answer awaited; the Spanish was made clearer with the identical meaning: "dentro de los 90 días siguientes a ..."), "Founded 2027" (owner's fact), "Done." and the repair captions over finished-work pictures (legal sign-off), and the Spanish of the not-a-contractor statements ("cotiza" for "bid on", "clasifica" for "rank": for counsel).
- **Start of the 72 hours (round 19).** PICK-021 says "within 72 hours" with no start; FEE-035 counts from "the release" of the homeowner's details, which PICK-022 ties to the confirm payment succeeding. The page says "within 72 hours of confirming". PICK-021's own line should say so too.
- **Whose clock for the 4 business hours (round 19).** Same choice as the calling hours: "8 a.m. to 8 p.m. where the job is" (JOB-007 says Arizona time; true today, and the rule must become job-local before a second time zone opens).

- **Calling hours (round 18 choice).** PICK-018 gives the business "8 a.m. to 8 p.m. Arizona time" to call. The page may not name a place, and a reader asked whose clock it is, so it says "between 8 a.m. and 8 p.m. where the job is". That is true today (the only open area is on Arizona time) and is the only reading that works nationally; PICK-018 and PICK-021 must say "the job's local time" before a second time zone opens.
- **JOB-007** fixes "business hours" to Arizona time; a national site needs each area's own clock (and the page currently points to the deadline in the pick email).
- **Emergency / urgent:** BIZ-030, PICK-044 and INT-006 say "emergency job"; WEB-008 says "urgent". The site uses "urgent" for the job and "emergency" only for 911.
- **Place names:** WEB-020, WEB-021, WEB-022 and WEB-025 put a town in page copy; the owner's national rule removes it from every page but the area page and Help.
- **Spanish:** every line above has a Spanish draft in `build/src/copy.py`; all need a native reviewer.

Round 25 wording: business headline is now "See the job first. Pay only for a pick you confirm." (meaning unchanged:
fee only on a confirmed pick). About no longer says "Laftly LLC runs Laftly."; the company name stays in the facts row
and footer (WEB-008/WEB-021: lawyer to confirm that is enough). New lead line over the launch-offer terms: "Your first
pick is free." (terms under it unchanged, FEE-010/WEB-005).
Round 26 wording: business headline is now "See the job first. Pay only when a homeowner picks you and you confirm."

## Round 46: business wording that now differs from the repo's fixed lines
The email line, the reach line, the steps and the fee questions on the business page were rewritten for clarity (site/build/src/copy.py, keys bz.*). When the site is folded in, the matching fixed lines (WEB-024 and its neighbours) need the same words or a decision to keep the old ones.
