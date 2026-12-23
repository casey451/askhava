Read-only review done: no files edited, no browser started. Text was pulled with a small Python parser from the four English pages, including the keyed copy table in each page's script (ZIP states, story captions, errors, toasts, aria labels, titles, descriptions). Scores below were set before I opened PLAN.md.

## 1. Scores (cold read, not inflated)

| Page | Score | Reason |
|---|---|---|
| Home `index.html` | 9.0 | Lede, ZIP states, story captions and close are tight and memorable; it loses points for one ambiguous caption, an undefined "confirm" in the privacy switch, and a clunky calculator label. |
| How it works | 8.6 | Honest and plain, but step 1's note contradicts itself, and the page never says what happens after you pick. |
| For businesses | 8.7 | Every rule is there and readable; it never says how you actually reach the homeowner until the refund rule, and two lines are longer than they need to be. |
| About | 9.0 | Best headline on the site after the slogan, and the name section is lovely; "Founded 2027" and one stiff help sentence hold it back. |

The site as a whole sits near 8.8. The fixes below are few, and most of the gap is clarity, not polish.

## 2. Lines below 9.5, most damaging first

| # | Page | Current text | What is wrong | Replacement |
|---|---|---|---|---|
| 1 | How it works, step 1 note | "You see the request before it goes out. If you don't change it within 30 minutes, it goes out as written. An urgent job goes out right away. Anything you add after is sent on." | Sentence 3 contradicts sentence 1 with no signal. "Sent on" is not US usage, and it is unclear whether the last sentence is about urgent jobs. | "You see the request before it goes out. If you don't change it within 30 minutes, it goes out as written. Urgent jobs are the exception. They go out right away, and anything you add later follows." |
| 2 | How it works, step 3 (missing line) | "...You hire the business directly. If nothing fits, pick no one." | The homeowner is never told the business must confirm, so "After they confirm" on the home page and the privacy lines have no anchor. The tired homeowner assumes pick means done. | Add after "You hire the business directly.": "The business you pick then has to confirm. If it doesn't in time, you're back to your other quotes." (Both facts are already on the business page.) |
| 3 | Home, privacy bullet | "The business you pick reaches you through a number that hides yours, or an email you share." | Same gap as #2 on the home page: the switch beside it says "After they confirm" and nothing has said who confirms what. | "The business you pick confirms, then reaches you through a number that hides yours, or an email you share." |
| 4 | Business, under the before/after table (missing line) | Table ends "Phone number: Never shared / Never shared" | The plumber's first thought is "then how do I call them?" The answer only appears three sections later, inside the refund rule. | Add one line under the table: "After you confirm, you call the homeowner on a Laftly number for that job, or use an email they share." |
| 5 | Home, story caption | "Every other job goes the same way." | "Every other" also means "every second one". It is a real stumble on a caption shown for about two seconds. | "Any other job goes the same way." |
| 6 | Business, lede | "Read it, then decide if you want to quote." | Soft and wordy next to the headline. | "Read it, then quote or pass." |
| 7 | Home and business, calculator checkbox | "It's a monthly price (counts as four months; fee capped at $75)" | A bracket, a semicolon and "capped" in a checkbox label. On the business page the same rule is the paragraph directly below. | Home: "It's a monthly price (counts as four months, fee never more than $75)". Business: "It's a monthly price". |
| 8 | Business, launch offer | "To get it, join within 90 days of Laftly's launch, or within 90 days of your trade opening on Laftly." | Repeats "within 90 days of" twice. | "To get it, join within 90 days of Laftly's launch, or of your trade opening on Laftly." |
| 9 | About, who runs Laftly | "Any message our system flags as needing a person goes to the owner too." | Passive and back-to-front; the reader waits 11 words for the verb. | "The owner also reads any message our system flags as needing a person." |
| 10 | About, page description | "Who we are, what we are for, and where the name comes from." | "What we are for" is awkward in a search result. | "Who we are, why we started, and where the name comes from." |
| 11 | Business, page title | "Laftly for Business" | Every menu, kicker and footer says "For businesses". | "Laftly for businesses" |

I left everything else alone. The lines I would defend against any further edit:
- "Tap one, or say it the way you'd tell a neighbor."
- "There's always something. Say it once."
- "See the job first. Pay only for a pick you confirm."
- "No calling around. No paying for a maybe."
- "We don't pick for you. We make a good fit easy to see."
- "#1 means first received, not first choice."
- "Ask for help, and that's who answers."

## 3. Repeats, and what to cut

- **Monthly-price rule, business page:** stated in the checkbox label and again in the paragraph right under it. Cut it from the label (row 7).
- **"You pick", How it works:** it is the third line of the headline and the step 3 heading. Keep both; it reads as an echo, not a repeat.
- **Non-ranking, How it works:** said three ways (step 3, "#1 means first received", "no paid placement"). Each carries a different fact; keep all.
- **"Your number is never shared..." sentence:** verbatim on home, How it works and About. Across pages that is a consistent promise, so keep it. On How it works, bullet 3 ends "Laftly never gives it to any business", which restates bullet 1; I would still keep it, because it is what makes "you can say no" clear.
- **"Not every business answers.":** home step 2, How it works step 2, About rules. Keep all three; it is the honesty line.
- **"A pick is a homeowner choosing your quote. You quote once..."** on home and business, and **"See the job first."** opening and closing the business page: deliberate bookends, keep.
- **"There's always something."** opens the story and closes the home page: keep.
- **"Say it"** appears four times on home (neighbor line, step 1, close, plus the How it works headline). It works as a motif; do not add a fifth.

## 4. Unclear or untrue-sounding

**Tired homeowner on a phone**
- What happens after the pick is never said (rows 2 and 3). This is the biggest hole.
- "After they confirm" on the privacy switch: who are "they", and confirm what? Row 3 fixes it without touching the button.
- "An urgent job" appears with no word on how a job becomes urgent. With a stuck garage door, that is the reader's own question.
- "If a business can no longer take jobs on Laftly" reads slightly as if the work happens on Laftly, and makes the reader wonder why. I have no replacement that keeps the fact, so I left it.
- "Quotes land on one private page" still sounds a little like quotes will come; "Not every business answers." right after it rescues it.
- "Founded 2027" on About and in its description reads as untrue to anyone visiting before 2027.
- "Laftly LLC is run by its owner", with no name, can read as evasive to a stranger. The sentence after it mostly earns the trust back.

**One-van plumber**
- Phone "never shared" against "call twice" (row 4).
- "No paying for a maybe" (About headline) sits against "whether or not the job goes ahead" (business page). A confirmed pick that falls through is a paid maybe to him. Both lines are true; the refund rule should stay close to the "whether or not" line, as it is now.
- "4 business hours (8 a.m. to 8 p.m. ..., every day)" by email only is tough for someone on a roof. The page is honest about it, and the "second address" tip is good.
- "Review a new sign-up within 4 days" is the first and only mention that sign-ups are reviewed. Nothing says what he needs to join.
- "Urgent job" is undefined here too, and it cuts his confirm time to 60 minutes.

**Separate list: text-message, legal and mock-only lines (not rewritten)**
- No text-consent wording is on these four pages, yet step 1 says "by text" and About says "Text HELP in your Laftly text thread". A reader who used the site chat has no thread; the Help page route covers them.
- Story captions "Done." and "The garage door opens again." over finished-work pictures: PLAN.md already lists these for legal sign-off as a possible promise of results.
- The footer says "You pick"; PLAN.md says the fixed statement says "choose" and the swap is a pending rule change.
- "Laftly isn't an emergency service" sits beside "urgent job"; PLAN.md treats this as deliberate.
- "This page is designed next." and "Nothing was sent. This is a preview." are mock-up strings and must not ship.
- "Laftly is open in Lake Havasu City." comes from area data, not copy, so it does not break the no-city rule.

## 5. Against PLAN.md

All replacements keep the repo's 20-word sentence cap noted in the plan.

| Row | What the plan records | Clash? |
|---|---|---|
| 1 | Round 19 item 6 set "An urgent job goes out right away. Anything you add after is sent on." Round 17 notes an urgent job's cards go out before the questions, photos and address, which then follow. | No clash on fact; my version says the same thing. It does undo a line a previous reader signed off. Confirm that "anything you add later" applies only to urgent jobs. |
| 2, 3 | Round 17: "details are shared only after the business confirms and the fee clears"; the switch was set to "Before you pick / After they confirm". Round 18 item 1 set the bullet. | No clash; these add the missing fact and leave the switch alone. |
| 4 | Round 17 item 9: the number is released in the signed-in portal, never in the pick email. The repo scan bars any line saying a number is "given or shared". | Possible clash: my line names no email and says neither word, but "a Laftly number" should be run through the scan first. |
| 5 | Round 18 item 2 chose "Every other job goes the same way." (replacing "One job per request. The rest work the same way."). No reason recorded against "Any". | Mild: it reopens a taken line by one word. |
| 6 | The lede is "the repo's own page wording". The plan's own journey text says "quote or pass". | Mild: it departs from repo wording; no rule cited. |
| 7 | Round 19 added "; fee capped at $75" to the home label because a reader misread it. | No clash on home (cap kept, reworded). Business trim is new. |
| 8 | Line 543: launch offer "Not shortened: no few-word form carries its exact meaning"; round 18: "reading unchanged; the owner's answer on per-area days is awaited". | Clash in spirit. My trim keeps both conditions, but I would hold it until the owner answers. |
| 9 | "flags as needing a person" was taste taken in round 18; the sentence derives from a fixed help rule and sits beside the HELP keyword. | Mild: keeps the phrase, reorders the sentence. Treat as optional. |
| 10, 11 | No reason recorded for either. | No clash. |

Three things I considered and dropped because the plan records a decision:
- Trimming "and we hope yours is soon" in the not-served state: declined twice as the owner's "coming soon" warmth.
- Merging the About lede into one sentence: declined for the 20-word cap.
- "Founded 2027": recorded as the owner's fact, with an open question that it must be true on the day it is published.

Files read: `/tmp/claude-0/s/471770139541/scratchpad/site3/index.html`, `how-it-works.html`, `business.html`, `about.html`, `assets/site.js`, `assets/home.js`, and `PLAN.md` (after scoring). My extraction script is at `/tmp/claude-0/s/471770139541/scratchpad/copyrev/ext.py`.

Nothing new for memory.
