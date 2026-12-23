# English copy review, round 20b (cold read, site3)

Method: text pulled from the four .html files with a small Python parser (visible text, alt/aria/placeholder/meta, and the JSON copy block that feeds the story captions, ZIP results, errors and calculator). No browser. PLAN.md, RULE_CHANGE.md and earlier reviews were not opened. Read as (a) a tired homeowner on a phone with a stuck garage door and (b) a one-van plumber.

## Scores

| Page | Score | Why |
|---|---|---|
| index.html | 9.0 | Hero, story captions, privacy and close are tight and human. Held back by a business headline that needs a glossary line under it, one clumsy calculator label, and a soft filler sentence in the "not open yet" result. |
| how-it-works.html | 8.9 | Honest and plain all the way down. Loses points for "in time" (no time given), the "One exception:" sentence, and one near-miss on the "jobs on Laftly" wording. |
| business.html | 8.7 | The plumber gets every fee and deadline straight. The same jargon headline, a tangled "4 business hours (...)" clause, and an example that stops one step short of the fee keep it from award level. |
| about.html | 9.2 | "No calling around. No paying for a maybe." is the strongest line on the site. Only the support paragraph wobbles (it says the owner answers, then implies a system reads first). |

Overall: 8.9. Nothing here is wordy or salesy. The gaps are a handful of lines, not the voice.

## Lines worth changing (most damaging first)

| # | Page | Exact text now | Problem | Exact replacement |
|---|---|---|---|---|
| 1 | index + business (H1, and business closing echo is fine as is) | "See the job first. Pay only for a pick you confirm." | "A pick" is house jargon in a headline. It only works because the next line defines it. A plumber reading cold stalls on the noun. | "See the job first. Pay only if you're picked and you confirm." |
| 1b | index (business lede) | "A pick is a homeowner choosing your quote. You quote once: no bidding rounds, no paid placement." | With headline 1 fixed, the definition is dead weight on the home page. (Keep the definition on business.html, where "the pick email" and "the pick lapses" need it.) | "You quote once. No bidding rounds, no paid placement." |
| 2 | index (calculator checkbox) | "It's a monthly price (counts as four months, fee never more than $75)" | A rule crammed into brackets on a checkbox. The clumsiest line on the home page. | "It's a monthly price. It counts as four months, and the fee is never more than $75." |
| 3 | business (Time to confirm) | "4 business hours (8 a.m. to 8 p.m. where the job is, every day), or 60 minutes when the homeowner marked the job urgent." | "Business hours" then "every day" in brackets makes the reader do the sum twice. | "4 hours, counted only between 8 a.m. and 8 p.m. where the job is, seven days a week. 60 minutes if the homeowner marked the job urgent." |
| 4 | business (fees) | "A $150-a-month yard service counts as $600." | The example stops before the answer the plumber wants. | "A $150-a-month yard service counts as $600, so the fee is $75." |
| 5 | how-it-works (step 3) | "The business you pick then has to confirm. If it doesn't in time, you're back to your other quotes." | "In time" with no time. The homeowner with a stuck door needs the number, and the site already states it on the business page. | "The business you pick then has to confirm: within 60 minutes on an urgent job, otherwise within 4 hours counted between 8 a.m. and 8 p.m. If it doesn't, you're back to your other quotes." |
| 6 | index (ZIP not open) | "We open one area at a time, and we hope yours is soon. Leave your email and we'll tell you if we open there." | "We hope yours is soon" is filler and leans toward a promise. | "We open one area at a time. Leave your email and we'll tell you if yours opens." |
| 7 | how-it-works (step 1) | "If you don't change it within 30 minutes, it goes out as written. One exception: a job you mark urgent goes out right away, and anything you add later follows." | "One exception:" reads like terms, not talk. | "If you don't change it within 30 minutes, it goes out as written. Mark a job urgent and it goes out right away, and anything you add later follows." |
| 8 | about (Who runs Laftly) | "The owner also reads any message our system flags as needing a person." | Follows "Ask for help, and that's who answers" and half takes it back. "Our system flags" is the only machine-sounding phrase on the page. | "Any other message that needs a person goes to the owner too." |
| 9 | index (privacy tab) | "After they confirm" | "They" has no one to point to. The line beside it says "the business you pick". | "After the business confirms" |

Everything else I would leave alone. Lines I tested against alternatives and kept: the hero lede, "Tap one, or say it the way you'd tell a neighbor.", all story and repair captions, "Free for you. The business you pick pays Laftly a set introduction fee.", "There's always something. Say it once.", "That's all of it. Where's the job?", "Say it once. See who answers. You pick.", "See the job first. Decide after.", "We don't pick for you. We make a good fit easy to see.", "Named for a corner that fits", "The rules that don't bend", and the ZIP and email error messages.

## Still unclear to the homeowner

1. Garage doors. The hero example is a garage door, but the six services are Plumbing, AC and heating, Electrical, Handyman, House cleaning, Yard care. Which one do I tap, and is my job even taken? "Tap one, or say it" helps, but the mismatch is the first thing this reader hits.
2. How long. The home page gives no sense of time. The one fact available (a business has 24 hours to quote) is only on How it works. Adding it to home step 2 would answer the question without promising anything.
3. Can I send sooner than 30 minutes without marking the job urgent? The step reads as a forced wait.
4. Does the fee end up in my price? The site says the business pays. It can't promise more, but the question will be asked.
5. Am I texting a person or a program? "A few short questions by text" and "our system flags" suggest a program. Nothing says so.
6. Who is the owner? The About page says "run by its owner" and gives no name.
7. "Quotes land on one private page." reads slightly like quotes will come. The caveat under it ("Not every business answers.") covers it, so I left it, but it is the closest the home page gets to that line.

## Still unclear to the plumber

1. Do the 60 minutes on an urgent pick run overnight? The 4 hours clearly pause outside 8 to 8. The 60 minutes are not said either way. Picks come only by email, so this matters.
2. "Repeat picks from the same homeowner are free for 180 days after the job closes." What closes a job, and who says so?
3. "Review a new sign-up within 4 days." Reviewed for what? Nothing says what I need to join (license, insurance, proof of anything).
4. How does the homeowner see my quote? "In order received, no ranking, no paid placement" is on the homeowner page but only half on the business page.
5. How is the fee paid (card on file at sign-up, or billed at confirm)? "Free to join" does not say whether a card is needed.

## Concerns on lines that are not mine to change

- "Founded 2027" (About facts and meta description): a founding year in the future as of today. Fine if the site goes live in 2027, wrong the day before.
- Launch offer: "within 90 days of Laftly's launch" gives no date and no place. A business in a town that opens later can't tell which clock applies. "Your trade opening on Laftly" also doesn't say "in your area". It doesn't say whether the free pick is applied automatically.
- Legal footer: "does not perform, bid on or supervise work" sits near "no bidding rounds" on business pages. Two meanings of "bid" close together. Not wrong, just a snag.
- how-it-works: "If a business can no longer take jobs on Laftly" is one step from the banned "jobs through Laftly" idea. Safer: "If a business is no longer on Laftly, its quote says 'no longer available.'" I did not put this in the table because it may change the fact (suspended versus left).
- Text consent: none of the four pages shows consent wording, though How it works says "by text" and "we also text you". Presumably it lives in the request flow. Worth confirming it appears before the first text on every path.
- "Text HELP in your Laftly text thread" (About): fine, left alone as a texting line.
