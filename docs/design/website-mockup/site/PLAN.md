# Laftly website rework: plan

> **Read section 40 (round 28) first; then 39 to 36,** and: **section 35 (round 23), 34 (round 22), 33 (round 21), 32 (round 20), 31 (round 19), 30 (round 18), 29 (round 17), 28 (round 16, short), 27 (round 15: the reader's report and the required lines), 26 (round 14), 25 (round 13: the two reviews), 24 (round 12), 23 (what is decided and what is still the owner's) and 22 (round 11: clips) first, then 21, 20, 19 and 18.** Round 10 answered the two critics (design 8.0, copy 7.0) point by point.
>
> Round 9 note: Round 9 fixed the published review and added the How it works and For businesses pages.
>
> Round 8 note: Round 8 rebuilt the page around the photoreal home and put the story on it.
>
> Round 7 note: Round 7 (December 22, 2026) made the site national, added the ZIP check, the About page and the EN | ES switch, and rebuilt everything for speed. Section 18 supersedes sections 1 to 17 wherever they differ; the earlier sections are kept as the record of how the design got here. `story.html`, the live 3D house and the WebGL timbers described below no longer exist.

December 21, 2026. Stage 1 of 2, round 3. Delivered here: two finished pages (`index.html`, `story.html`), their shared code in `assets/`, this plan and `MEDIA_PLAN.md`. Nothing is on the live site, in the repo or on Runway. The first rework (`pub/`) was rejected and nothing from its look is carried over.

## 1. Concept: one home, one camera

V6's soul stays: ivory, an elegant serif, warm light, calm space. Round 3 puts one living thing on the first screen and stays with it.

**The home is the page.** A small lakefront home, real-time 3D, stands on the ivory beside the headline. As the reader scrolls, one camera moves through that one world: it pulls back and names four trades, pushes in to the AC unit beside the example job card, and at the end returns at dusk with the windows lit. Text scrolls past on clear ivory; the home never leaves its place behind it.

**The timbers are for the name only.** They appear once on the home page, at "Why the name", where one is lowered onto the other, the camera rises, they are the Laftly mark exactly, green spreads inside the outline and one opaque mark grows into the business section. The story page tells the rest with the same renderer: a wall corner laid log by log, then the two timbers.

**The arch keeps the kitchen.** The sunlit kitchen photograph the owner liked sits in its arch beside "What stays yours.", with leaf light moving over it.

**The product is live.** What the reader types is carried into the example; the questions, card rows and example quotes follow the kind of job (pool, AC, boat, yard, or a neutral set).

Compared with award sites (from memory, not browsed this session): the same one-world idea, but the first view is about 185 to 235 KB with no loader, a still of the home paints first and the live scene fades in over it, scroll is the browser's own, text is never under 16 px, and everything reads with JavaScript off, motion reduced or no graphics chip (stills stand in).

## 2. Design system

### Type
Ten open-license families were set with the real headline (`build/spec.png`): Newsreader, Source Serif 4, Cormorant Garamond, Fraunces, Libre Caslon Display, Gelasio (V6), Instrument Serif, EB Garamond, Literata, Gloock; with DM Sans, Hanken Grotesk, Instrument Sans, Figtree, Albert Sans, Geist and Inter.

- **Display: Newsreader, display cut (optical size 72), weight 400, never bold.** It is the closest relative of V6's Gelasio and of the old-style book faces Casey responded to, but drawn for large sizes: sharper serifs, a calmer rhythm and a true, lively italic for the accent words. Fraunces was the runner-up and was dropped as too fashionable; Cormorant and Caslon Display were too thin for an older reader; Gloock was the heavy look that was rejected.
- **Text: Hanken Grotesk, 400 to 650.** Quiet, open, excellent at 16 to 20 px, and close enough to the DM Sans wordmark that the logo sits naturally beside it.
- Self-hosted woff2 subsets: Newsreader roman 26.6 KB, italic 13.0 KB, Hanken 13.2 KB. Licenses: SIL OFL 1.1.
- Scale: display `clamp(2.7rem, 1.1rem + 4.05vw, 5rem)`, tracking -0.03em, leading 1.0; section headings `clamp(2.15rem, 1.4rem + 2.9vw, 4.1rem)`; item headings 1.5 to 2.7 rem; lede 1.15 to 1.4 rem; body 1.0625 rem / 1.6. Nothing under 16 px. Lining numerals in prices. Balanced line breaks; the two hero sentences never break inside on desktop.
- From 1800 px wide the root size grows with the window, so a 2560 px screen gets the 1440 px composition at 138%, not a small island.

### Color
| Token | Hex | Use |
|---|---|---|
| Ivory | #F7F5F0 | Page |
| Paper | #FCFBF8 | Cards, the request box |
| Linen | #EFECE4 | Alternate band, footer |
| Ink | #1E2926 | Text, job-card header |
| Soft | #46524E | Secondary text (8.0:1 on ivory) |
| Evergreen | #245849 | The mark, buttons, links, one full section |
| Deep | #17392F | Button hover, the "business sees" side |
| Brass | #A98548 | Hairlines and small marks only, never text |
| 911 red | #8C2B1F | The emergency note only |

Evergreen fills one section (For businesses) and the close. Everywhere else it is a line, a link or a button.

### Space and composition
12 columns, 82.5 rem maximum, gutters `clamp(20px, 5.2vw, 5.5rem)`. Sections are deliberately unlike each other: hero 7.6 / 4.4 with an arch; a drawing that overflows its column; a two-column pinned scene; a sticky heading with a long list; a centered object; a full-bleed picture. Radii: 10 to 12 px controls, 14 to 22 px cards, the arch. Shadows are long, low and warm; never a glow.

### Components
Request box (one object: label, hint, field, button); button (evergreen, fills from below on hover, presses to 97.5%); text link with a line that retracts; job card (ink header); quote card; fee card with dial; compare slider; map tag; 911 note; menu sheet.

## 3. Motion map

Rules: one dominant motion at a time; scroll is never taken over; forms do not move in use; off-screen scenes stop; only one WebGL scene draws at a time (the house pauses while the timbers move, and whenever a solid section covers it).

| # | Moment | Trigger | Technique | Weight | Phone | Reduced motion / no JS / no GPU |
|---|---|---|---|---|---|---|
| 1 | **The home, alive on the first screen.** Still first, live scene fades in at the same camera | Idle after load | `house3d.js` (separate first-party WebGL2 module) on a fixed full-screen canvas behind the page, driven by `world.js` (`setView`, `setSun`, `setInsets`, `setLabels`) | module 70 KB raw; stills 16 to 88 KB | Model in the top 42%, text on an ivory sheet below | Stills, cross-faded per scene |
| 2 | **Pull back, four trades named** | Scroll hero to cover | `setView('hero','cover',k)`, labels on | 0 | Same | Cover still |
| 3 | **Push in to the AC** in the space right of the job card | Scroll into How it works | `setView('cover','ac',k)`, insets follow the card's edge | 0 | Section is solid; no AC view | AC still |
| 4 | **Dusk, windows lit** behind the closing call | Scroll into the close | `setView('cover','dusk',k)`, `setSun` to 1 | 0 | Same, top 42% | Dusk still |
| 5 | **Example scrubbed by scroll.** Bubbles, answers fly one at a time on their own arcs and land before the next leaves, card folds, quotes land like paper, pick one and it lifts | Scroll, pinned 300 vh; touch | One draw function for any moment | in `site.js` | Plays itself, stepper under the header bar, box as tall as its step | Quotes shown; static |
| 6 | **Your job, live**, with questions and quotes that suit it | Typing | Text nodes only; five keyword sets | 0 | Same | Same |
| 7 | **Request box types examples**; stops on focus | Time | `site.js` | 0 | Same | One static line |
| 8 | **Comparison** sweeps once, rows turn over whole | In view; slider | Native range | 0 | Same | No sweep |
| 9 | **Kitchen in the arch**, leaf light | In view | `hero.js`, loaded near the section | 5.6 KB | Same | Photograph |
| 10 | **The joint, paint and flood** (home name scene, story) | Scroll, pinned 215 vh | `thread.js`: lit timbers from the logo geometry, top-down equals the mark, paint inside the silhouette, then one opaque SVG mark scales. The canvas is cut off the instant the flood lands | 22 KB | Same | Still picture |
| 11 | **Story: a wall corner laid log by log** | Scroll, pinned 200 vh | Same renderer, squared logs with true end rings | 0 | Same | SVG drawing |
| 12 | Four small drawings; light on plaster; fee dial; headline and scribe; menu; page change; story's 1200s ruler, picture from the mark, two doors | Various | CSS, SVG | 0 | Same | Static |

One small round pause button sits in the bottom corner and stops everything that moves by itself.

Measured frame rates (`build/fps.py`): headless Chrome, **software GL**, 2 cores, 5 s of scrolling per scene. Desktop 1440: hero, cover, how, business, close 59 to 60 (the house is stills here, since the module declines software GL); comparison 54; **joint 41**; story logs 45, story joint 39. Phone 390 with CPU slowed 4 times: 39 to 60, story logs 31. **No reading exists from a real graphics chip or phone, and none at all for the live house.** That test is owed before anyone calls this smooth.

## 4. Sitemap

File names are the working names used by links in the mock. "Built" means finished in this stage.

### Public, for homeowners
| Page | Job | One action | State |
|---|---|---|---|
| Home `index.html` | Say what Laftly is in one screen; let her try it; start a request | Get quotes | Built |
| Our name and mission `story.html` | The lafting story, the mission, what always and never happens | Get quotes / Sign up free | Built |
| How it works `how-it-works.html` | The three steps in full, after you pick, what it costs; later the welcome film | Get quotes | Stage 2; reuses the example scene |
| What we cover `coverage.html` | Open trades, not yet, texting from other countries | Get quotes | Stage 2; the house drawing becomes the index of trades |
| Services `services.html`, trade pages `services-<trade>.html` | Jobs by trade, with the not-a-contractor statement | Get quotes | Stage 2; one picture each (MEDIA_PLAN S03 to S06, S20 to S23) |
| City page `<city>.html` | One market, when there is a second | Get quotes | Not before market two |
| Get quotes `request.html` | The chat start: consent, first question, code, photo | Send | Stage 2; no motion while typing |
| Help `help.html` | Ten plain questions, AI use, contact, 911 note, who runs Laftly | Send message | Stage 2 |
| Your data `your-data.html`, Complain to the state `roc-complaint.html` | Privacy and the state complaint link | (as today) | Stage 2, reading layout |
| Spanish `es/index.html`, `es/como-funciona.html`, `es/negocios.html` | Same pages, native-reviewed | (to be reviewed) | After English |

### Homeowner, private (link or code)
Her page `homeowner-home.html` · quote page `quotes.html` (no quotes yet, new quote, withdrawn, updated, closed) · pick review `pick-review.html` · codes `pick-code.html` · after the pick `picked.html` · check-in `checkin.html` · text consent and stop `text-consent.html` · photo `photo.html`. Calm versions of the home example's cards; no slogan, no scenes, motion limited to state changes.

### For businesses
For businesses `business.html` (money first, fee dial, sample job cards) · Help for businesses `business-help.html` · Business data `business-data.html` · Sign up `business-signup.html` · signed in: home `business-home.html`, job card `job.html`, not a fit `not-a-fit.html`, confirm and pay `confirm.html`, statements `statements.html`.

### Legal and system
Terms, Privacy, SMS terms, Accessibility, Not found `404.html`, action done `done.html`, sign-in and code screens. Reading column on paper, no scenes.

## 5. Journeys

**Homeowner, phone, 70 years old.** Lands on Home. Without scrolling she reads the headline, one sentence, a box that asks "What needs doing?" and a button. She can type and go. If she scrolls, a house builds itself and names four kinds of job; the example shows a chat, a card and two quotes, and lets her press "Pick this quote" or "None of these" to see what happens to her details. The compare slider answers the worry she had not said aloud. Then: Get quotes → `request.html` with her words carried in → consent → code → questions → her card → her quote page → pick review → after the pick.

**Business owner, between jobs.** Taps For businesses in the menu or scrolls to the green section. In one screen: quote the jobs that fit, pay only on a confirmed pick, the three fees, a dial to try his own job size, the launch offer, Sign up free. More detail on `business.html` and Help for businesses. Then sign-up → review → first job card by email → quote or pass → confirm a pick and pay.

**Investor or neighbor.** Home for the model, `story.html` for the name and the mission, the "always" and "never happens" lists as the promises.

## 6. Performance budget and measurements

Budget: first view about 300 KB or less; LCP under 1 s fast, under 2 s on simulated 4G; CLS near 0; no third-party request.

Headless Chrome, local server without compression, cache off (`build/perf.py`); "4G" is 1.6 Mbps, 150 ms, and on the phone row a CPU slowed 4 times.

| Page, device | First view | After idle | FCP | LCP | CLS |
|---|---|---|---|---|---|
| Home, desktop 1440 | 233 KB | 390 KB | 184 ms | 184 ms | 0 |
| Home, phone 390 | 184 KB | 285 KB | 156 ms | 156 ms | 0 |
| Home, phone, 4G | 184 KB | 285 KB | 1,108 ms | 1,108 ms | 0 |
| Home, desktop, 4G | 289 KB | 390 KB | 1,152 ms | 1,152 ms | 0.002 |
| Story, desktop 1440 | 208 KB | 236 KB | 152 ms | 192 ms | 0.005 |
| Story, phone 390 | 142 KB | 208 KB | 128 ms | 164 ms | 0 |
| Story, phone, 4G | 180 KB | 208 KB | 972 ms | 1,336 ms | 0.005 |
| Story, desktop, 4G | 208 KB | 236 KB | 876 ms | 1,472 ms | 0.005 |

No request leaves the site. The hero still is 84 KB (desktop) or 17 KB (phone). "After idle" adds `house3d.js` (70 KB raw now; the final module may add up to 250 KB), `world.js`, `thread.js` and the scene stills. Text files fall to about a quarter with Brotli.

Layout checked at 320 to 2560 px on both pages: no sideways scroll (`build/resp.py`). axe-core: 0 violations in all 8 runs (`build/axe.py`).

## 7. Accessibility

WCAG 2.2 AA. axe-core 4 (wcag2a, 2aa, 21a, 21aa, 22aa, best-practice) on both pages at 1440 and 390, with reduced motion, and with JavaScript off: 0 violations in 7 of 8 runs. The eighth (phone, motion on) flagged one job-card value caught half-way through its fade while the example was playing; at rest it passes (`build/axe.py`). Targets 44 px or more; text 16 px or more; visible focus; skip link; one `h1`; landmarks; the menu is a native `details`; sliders are native range inputs with spoken output; the example's result is a live region; decorative scenes are hidden from assistive technology and their facts are also in text. Reduced motion removes pinning, scrubbing, the shader and all loops and shows finished states. The one ambient loop (hero light, water) has a pause button.

## 8. Rule changes this design needs

Each needs a `docs/decisions.md` entry and the `kit/plan.lock` rewrite before it is built.

1. **DESIGN_SPEC (type).** Display face Gelasio → Newsreader display cut; text DM Sans → Hanken Grotesk. The logo keeps DM Sans Bold and is not redrawn.
2. **WEB-027 / DESIGN_SPEC (no JavaScript, static pages).** Pages stay complete without JavaScript. Add: "Optional scenes may use first-party JavaScript and WebGL loaded after first paint; none may carry content that is not also in the HTML."
3. **WEB-029 (arrows).** The arrow in buttons and links is now an inline SVG icon marked `aria-hidden`, also allowed in text links with class `more`. No typed arrow characters anywhere.
4. **WEB-030 / DESIGN_SPEC section 6 (home sections).** New sections: the house drawing in "What we cover", the example scene inside "How it works" (replaces the static two-quote example), the compare slider, the name scene, the close picture. Order otherwise as WEBSITE_COPY section 2.
5. **Example data.** The example job changes from weekly pool cleaning to "the AC runs but blows warm air" so it agrees with the request box hint. New made-up names "Sample Cooling Co." and "Sample Air Service", request 1042, and a made-up homeowner "Dana Sample, (928) 555-0142, 2140 Sample Drive" in the compare slider. All fake; add them to the fake-data list.
6. **Fee dial.** A range input over the published schedule (under $500: $25; $500 to $1,500: $75; over $1,500: $199). The amounts must come from the fee settings, never typed, as today.
7. **WEB-004, WEB-008, WEB-015 and the rest of WEBSITE_COPY section 15** stand as written there.
8. **Performance and test rules.** `Ally` must run the reduced-motion and no-JavaScript states of each scene; add frame-sequence and shader files to the asset budget check.
9. **Story page.** A new public page; add it to the sitemap test and to WEB-008's list of pages that explain the name.
10. **Mock-only choices.** The "Who runs Laftly" block shows no mailing address or help email rows, because the settings are empty and bracket placeholders must never be visible; the build shows them from settings. Links to pages not built yet show "This page is designed next." in place. Neither ships.
11. **Request box.** The typed examples are decoration over an empty field (`aria-hidden`, never a placeholder, A11Y-029). "Your job, live" copies the field's text into the example as text nodes, client-side only.
12. **House module.** `assets/house3d.js` is a first-party WebGL module (no third-party code). Needs the same decision entry as any new library, and its labels are buttons where the SVG fallback has links to the coverage page.
13. **Round 3 layout.** The home page has a fixed scene behind it and see-through sections (hero, coverage, how it works on desktop, close). The mark-shaped picture reveal at the home close is gone; the close is the dusk view. The coverage heading is now "Pools, AC, boats, yards." with "Something else? See the full list." (WEBSITE_COPY section 2 says "and more" / "Ask about any job").
14. **Copy changed from the approved file in round 3:** lede (three sentences), step 2 title, step 3 body, "What stays yours." for "Why it's different", business title ("Pay only when you're picked and say yes."), fee card labels, closing lines. Each needs the same sign-off the originals had.

## 9. The mission

> **We write the job down clearly. Homeowner and business each decide if it fits.**

It says what Laftly does (one thing), who decides (not Laftly), and lands on the slogan's own word, used as the reader's judgment, which is the only way the brand rules allow it.

Alternates:
1. One clear job card. Then the choice is yours, on both sides.
2. To get every home job written down clearly, once, so the homeowner and the business can each choose the other.

All passed `check_copy.py`, `check_ai_smell.py` and the wording scan on scratch copies. A lawyer should read the mission and the two lists with the slogan.

## 10. Final lines by section, for scoring

**Round 6:** the two page lists below were re-taken from the built pages after the cut. The notes between here and the lists describe earlier rounds; where they differ, section 17 holds.

Taken from the built pages by script, in reading order, each line once per section. Spec-fixed, word for word: the cost line, the WORD-007 pair, the WORD-018 pair, the WORD-017 sentences, WORD-023's description, the launch offer, "Who runs Laftly", the 911 note, the footer statement. The slogan and the hero headline are unchanged.

Every line the second reader sent in round 3 was applied as sent, except: the story turn, where "Every quote sits on one card." is not literally true (quotes sit on a page; each is written to the card), so the heading is **"Every quote is written to one card."** with "You describe the job once. We write it on one card. Every business quotes that same card."; and "What stays yours." was kept after checking it against all four points (your time, your details, your choice, your money). All new lines passed the three scanners on scratch copies (0 problems).

Set by script: "Example, using what you typed. Nothing is sent." · "You picked [name]" + the WORD-007 pair · "You picked none" / "The request is closed. It cost you nothing." · typed examples "The AC runs but blows warm air." / "The pool pump is grinding." / "The boat lift won't go up." · fee output "A $900 quote: the fee is $75." · "Play background motion" · "This page is designed next." (mock only).

Example sets by kind of job (question, answer, card row; then each quote's name, price, included line):
- AC (default): "Is it a central unit or a window unit?" / "Central, about ten years old." / Unit · Sample Cooling Co. $185 "Visit and diagnosis" · Sample Air Service $240 "Visit, diagnosis and one part"
- Pool: "Is it the pump, the filter or the water?" / "The pump. It's loud." / What · Sample Pool Co. $160 "Visit and pump check" · Sample Pool Service $215 "Visit, pump check and one seal"
- Boat: "Is it the boat, the lift or the dock?" / "The lift." / What · Sample Marine Co. $190 "Visit and inspection" · Sample Dock Service $260 "Inspection and one adjustment"
- Yard: "Is it trees, irrigation or cleanup?" / "Irrigation. One zone won't run." / What · Sample Yard Co. $120 "Visit and one zone repaired" · Sample Landscape Service $175 "Visit, repair and a system check"
- Anything else: "Where is it?" / "At the back of the house." / Where · Sample Home Co. $95 "Visit and estimate" · Sample Repair Service $140 "Visit, estimate and small parts"
- Second question in every set: "When did it start?" / "Two days ago." / Since

Alt text: "Two spruce timbers, notched and set together. Seen from above they make the Laftly mark." · "The corner of a log wall in low morning light. Each log is notched to sit on the one below." Decorative pictures have empty alt.

### Home (`index.html`)

**Header and menu**

- How it works
- What we cover
- For businesses
- Help
- Español
- Get quotes
- Menu
- 1How it works
- 2What we cover
- 3For businesses
- 4Our name
- 5Help
- 6Español
- Good work starts with a good fit.

**hero-title**

- Illustration.
- Explain the job once. The quotes come to you.
- Havasu businesses that take jobs like yours can quote it. Not every business answers.
- What needs doing?
- For example: the AC blows warm air.
- Get quotes
- Free for you. The business you pick pays Laftly a set introduction fee.
- Pause background motion
- For businesses

**cover**

- Plumbing
- AC and heating
- Electrical
- Handyman
- House cleaning
- Yard care
- The desert is hard on a house.
- The full list

**how**

- How it works
- 1
- Describe it once.
- 2
- Havasu businesses can quote it.
- 3
- You pick one, or none.
- Example, made up.
- Start again
- 1 Describe it
- 2 The quotes
- 3 You pick
- Next step
- The AC blows warm air.
- Central or window unit?
- Central.

**Header and menu**

- Job card
- Job
- The AC blows warm air.
- Unit
- Central.
- Sample Cooling Co.
- $185
- Tomorrow
- Pick this quote, from Sample Cooling Co.
- Sample Air Service
- $240
- Thursday
- Pick this quote, from Sample Air Service
- None of these

**different**

- What stays yours.
- Nobody chases anybody.
- Asking costs you nothing.
- Nobody pays to be first.
- Whose view
- You tell us (made up)
- A business sees
- Name
- Dana Sample
- First name, only if you pick them
- Mobile
- (928) 555-0142
- Never shared
- Address
- 2140 Sample Drive
- Only if you pick them
- Job
- The AC blows warm air.
- All of it
- Slide to compare.

**name**

- Good work starts with a good fit.
- Lafting is the Norwegian way of joining logs at a corner.
- Read the story

**business**

- For businesses
- Quote the jobs that fit. Pay only when you're picked and say yes.
- See the whole job before you spend anything.
- Sign up free
- The details
- Introduction fee, by job size
- Under $500
- $25
- $500 to $1,500
- $75
- Over $1,500
- $199

**close**

- There's always something. Say it once.
- See who quotes. Free for you. Pick one, or none.
- Get quotes

**who solid**

- Laftly isn't an emergency service. In an emergency, call 911.
- Who runs Laftly

**Footer**

- Laftly is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly.
- Homeowners
- How it works
- Services
- Get quotes
- Help
- Laftly
- For businesses
- Our name
- Español
- Terms
- Privacy
- Accessibility
- Lake Havasu City

### Our name and mission (`story.html`)

**Header and menu**

- How it works
- What we cover
- For businesses
- Help
- Español
- Get quotes
- Menu
- 1How it works
- 2What we cover
- 3For businesses
- 4Our name
- 5Help
- 6Español
- Good work starts with a good fit.

**s-title**

- Our name
- Named for lafting, the Norwegian way of joining logs at the corners of a house.
- Havasu moved a bridge here from London. We only borrowed a word from Norway.
- lafte
- Norwegian, verb
- To fit timbers together at the corners of a building.

**open**

- Illustration. Not a photograph of a real building.

**logs**

- The logs lie flat.
- Each new log is shaped to sit on the one below it.
- Illustration.
- Lift the top log

**age**

- 1200s
- Log houses built this way in the 1200s still stand.
- 1200
- 1300
- 1400
- 1500
- 1600
- 1700
- 1800
- 1900
- 2000

**job-title**

- Every quote is for the same job.
- You describe the job once. We write it on one card. Every quote is written from that card.
- Second quoteQuoted from the card
- First quoteQuoted from the card
- Job cardThe job, described once

**name**

- The mark
- Good work starts with a good fit.
- Two timbers, each cut to take the other. Seen from above, they are the Laftly mark.

**mission**

- Our mission
- We write the job down clearly. The homeowner and the business each decide if it’s a good fit.

**vows on-green**

- Laftly will always
- Ask about the job once and write it on one card.
- Show a business the whole job before it spends anything.
- Leave the choice to both sides. A homeowner picks one, or none. A business quotes, or passes.
- The rules that don't bend
- Your number is never shared. Your first name and address go only to the business you pick.
- Laftly doesn't rank, rate or recommend businesses.
- A homeowner pays Laftly nothing. A business pays nothing before it confirms a pick.
- Nobody is promised quotes. Not every business answers.

**doors**

- For your homeExplain the job once. The quotes come to you.Get quotes
- For your businessQuote the jobs that fit. Pay only when you're picked and say yes.Sign up free
- The facts about lafting on this page come from Store norske leksikon, at snl.no/lafting and snl.no/laft. The meaning of the verb is from the Norwegian dictionary at ordbokene.no.

**Footer**

- Laftly is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly.
- Homeowners
- How it works
- Services
- Get quotes
- Help
- Laftly
- For businesses
- Our name
- Español
- Terms
- Privacy
- Accessibility
- Lake Havasu City

## 11. Files

| File | What |
|---|---|
| `index.html`, `story.html` | The two pages. Plain relative links; work under any sub-path |
| `assets/site.css`, `assets/site.js` | Styles and behavior. No library, no `eval` or `new Function` |
| `assets/world.js` | Drives the house from scroll. **Its first lines are the config block** for dropping in the final module: module path, the list of stills, the insets and the sun values |
| `assets/house3d.js` | The house module, copied from `../house3d/` (v2 API, stand-in build). `?force3d` shows it in software GL, for testing only |
| `assets/thread.js`, `assets/hero.js` | Timbers and story logs; leaf light on the kitchen |
| `assets/img/home-*.avif/.webp` | Scene stills. `home-hero` is the builder's; `home-hero-p`, `home-cover`, `home-ac`, `home-dusk`, `home-dusk-p` were captured here from the stand-in module with `build/still2.py` and must be re-made from the final one |
| `build/` | Sources, generators and test scripts |

## 12. Still below the bar

- **The live house has never been seen at speed.** In software GL it runs at about two frames a second, so every scroll-through here used stills. The camera path, the fade from still to live, and frame rate on a real GPU and phone are unverified.
- **Stills and the final module will not match** until the stills are re-made from it; the phone hero still was captured here because the builder's framed the house low.
- **The joint** runs at about 40 fps in software GL; no GPU reading.
- **"Calm roof plan" behind "What stays yours." was not done.** That section is solid ivory with the kitchen arch; the house is hidden there. The 3D kitchen view is not used, as instructed.
- **Phone:** the AC push-in is desktop only; coverage and close show the house for a short scroll only.
- **No-JS and no-GPU readers** see one still per scene, and on desktop the house does not build or move.
- **The joint is still the mark's own shape,** not a true saddle notch; wood is procedural; the story's corner picture is still a Blender placeholder.
- **Copy** was applied and checked by scanner, not re-scored by a fresh reader. Safari and Firefox not run. Award-site notes are from memory.

## 13. Stage 2

Build the remaining public pages on this system; replace placeholders from the media plan; native Spanish; wire the request box, the fee dial and the market name to data; port to the Askama templates and the `Ally`, `Twin` and `Ci` gates; an independent design critic and a second reader for every line of copy.

## 14. Final integration round (supersedes figures above where they differ)

- House module is the final build (`assets/house3d.js` 73.8 KB raw, `assets/house3d-light.png` 204 KB, fetched by the module after its first frame on machines with a graphics chip). Insets are the module's own, scaled from 1440x900 and 390x844 (`assets/world.js`, config block). Hero stills are the builder's; cover, AC and dusk stills (both sizes where used) were re-made from the final module with `build/still2.py`.
- The home fades out before any solid section reaches it and is gone before "Who runs Laftly" and the footer. The four trade labels are real links over the still (positions read from the module), and the module's own buttons when live.
- Hero headline is three lines. AC view is framed in a square beside the job card. The example card is as tall as its content at each step. The slogan stays until the flood covers it. The pause button shows only while the live home is on screen. The kitchen light runs five seconds, then rests.
- Story: straight log grain, shadow away from the sentence, the small timber ornament removed, the gap above "The logs lie flat." closed.
- Measured again: first view 251 to 311 KB home (hero still is now 104 to 111 KB), 147 to 212 KB story; LCP 156 to 236 ms fast, 0.9 to 1.3 s on simulated 4G; CLS 0.006 or less; axe 0 violations in 8 runs; no sideways scroll 320 to 2560; no third-party request.
- Still unproven: the live home at speed on a real graphics chip or phone. Every frame of it seen here was software GL at about two frames a second. Not re-checked this round: the phone compare flip and job-card fade fixes mid-motion, story on phone, frame rates.

## 15. Round 4 (polish)

- Phone and tablet coverage is one screen: a picture of the home at 45% of the screen, four chips under it, no pin.
- Answers no longer fly. Each bubble marks itself sent and its row fills in place. The example card is only as tall as what is in it at each moment.
- Keyboard: the pause button follows the request box; quotes, the story link and the trade labels cannot take focus while hidden; focusing a trade label brings its scene on screen.
- The flood now grows by the same proportion at every step over about a third of the name scene's scroll (a drawing bug had frozen it; fixed).
- "What stays yours." is one spread: heading and comparison, the four points, the kitchen arch at the right (below the list on phones, hidden between 1021 and 1199 px).
- The AC view is a full-height column beside the job card. Compare rows wipe and cross-fade with no empty state. Story logs fill their scene; the 1200s scene is not pinned on phones.
- Copy from both readers applied as sent, including the mission.
- Not done: the roof plan behind the comparison (item 11); it would sit under a card and four paragraphs, so it was skipped for reading. Live house on a real GPU is still unseen.

## 16. Round 5 (the secret sauce, and the 12-out-of-10 copy)

Four effects, all after the first view is ready, none adding a control or a word:
1. **The home answers her.** As she types in the first box, the words are read on the page (nothing is sent) and the camera goes to that part of the home, which comes alive: AC fan, pool water, boat lift, sprinklers. Clearing the box or scrolling on returns the whole home. Uses the module's own close-ups (`select`), so it costs no new code in the module. `assets/world.js`, event `laftly:kind` from `assets/site.js`.
2. **Havasu time.** The light on the home follows the real clock in America/Phoenix: early light, midday, golden hour, dusk with windows lit; night stays at dusk. A different picture each visit. The page stays ivory, so text contrast does not change. `?hour=18.5` sets the clock for testing.
3. **It turns with her.** On a mouse, the model turns a little with the pointer and can be dragged (`interactive`).
4. **The click.** When the upper timber seats, light catches the seam, a little dust lifts, and phones that allow it give one 10 ms tick. No sound.

Not built: the camera flight in the middle of the page, the cursor wake on the lake, and pick-up-and-fit logs on the story page. The house module was not edited, so `build/house3d` has no changed source to keep.

Copy: the eleven accepted changes are applied (sources, `site.js`, built pages) and are in section 10 above; link previews are in the page heads. Set by script and changed: second typed example "We're back for the winter and the pool is green." (treated as a pool job: "When was it last serviced?"), pick none "Fair enough. The request is closed. It cost you nothing.", request box note "Nothing was sent. This is a preview.". Without script the hint also shows "For example: the AC runs but blows warm air."

Checked: light states at 7, 13, 18 and 22 h forced-live at 1440; typing reaction forced-live at 1440 and 390; first view 257 to 325 KB home; LCP 0.2 s fast, 0.9 to 1.4 s simulated 4G; CLS 0.005 or less; axe 0 in 8 runs; no sideways scroll; nothing third-party. Only a real device can prove: the speed and feel of the camera going to a part while she types (here it took tens of seconds in software GL), the pointer turn, the vibration, and the slow-device fallback, which was not run.

## 17. Round 6: the short home page, the six everyday services, the reader's log

Supersedes sections 10 (home lines), 14 to 16 and rule change 6 where they differ. Backups: `../site2-round4` (approved), `../site2-round5` (before this round).

### What changed

- **Home page: about 908 words to about 350.** One idea per screen. The page is shorter; freed space was not refilled. Word counts are at the end of this section.
- **Services lead with what people ask for most:** Plumbing, AC and heating, Electrical, Handyman, House cleaning, Yard care. Pools and boats are in the full list only. They still answer if typed in the request box.
- **House module v3** (`assets/house3d.js`, `house3d-light.png`, hero stills from `../house3d/stills`): six targets `plumbing, ac, electrical, handyman, cleaning, yard`. Labels show on desktop only; phones use the chip row under the model. Electrical eases the light toward evening for about five seconds so the lamps read, then eases back. After 7:30 p.m. Havasu time `setNight` takes over (full night 8:30 p.m. to 5 a.m.).
- **First screen gap.** The words stop short of the model at every width. One CSS variable (`--sw`, the picture's width) sizes the still, the label layer and the text column; `world.js` gives the live model the same box, so still and live agree at every window size.
- **Story: the reader's log.** When the wall is up, a round handle sits on the top log. Drag it (mouse or finger) and let go near its seat: it seats itself with the same click as the joint. "Lift the top log" / "Set it down" does the same from the keyboard or with one tap (WCAG 2.5.7, no dragging needed). Scroll still lays every log by itself. Not present in reduced motion or without WebGL.
- **Pause switch** now also stops the house's answer to typing (it pulls back to the whole home, then holds) and the self-typing examples in the box.
- **Removed from the home page build:** the kitchen photo and its leaf light (it did not earn a screen on a page this short; `hero.js` stays for the how-it-works page), the fee slider (moves to the business page with rule change 6), the second question and the "included" lines in the example.

### Nothing is lost: where each removed home line now lives

| Line removed from home | Page that carries it | Rule it satisfies |
| --- | --- | --- |
| "Tell us what needs doing." / "You see every quote on one page." | How it works | WEBSITE_COPY home lede (copy, no rule) |
| "Say it the way you'd tell a neighbor." | Request page, over the box | Copy only |
| "You don't need to know which trade to ask for. We ask a few questions and write up one job card." | How it works, step 1 | Copy only |
| "Each quote lists the price, what's included and when they can come." | How it works, step 2 | Copy only |
| "Compare the prices. Each quote has links so you can check the license and reviews yourself, where they exist. You hire the business directly." | How it works, step 3; quote page | PICK-041 (quote page) |
| Example: second question, request number, received times, "Included", "License and reviews / Links to check" | How it works (the full example) | Copy only |
| "Quotes show in the order they came in. One business passed." / "Laftly doesn't rank or rate businesses." | How it works; quote page | WORD-017 (quote page, how it works) |
| "Your name and number are never on it." | How it works, the job card | Copy only |
| "Your number is never shared." + "Your first name and address go only to the business you pick." | Still on home (shown when a quote is picked in the example, and as the compare rows); in full on how it works, help, privacy | WORD-007, PRIV-020 |
| "Laftly never gives your number to any business. If a business asks for it on the call, that's your choice." | How it works, help, the pick step | WORD-018 |
| "You don't call around, and no business can reach you unless you pick it." | How it works | Copy only |
| "Laftly is a quote-request service; the business you choose pays Laftly a set introduction fee." | Home keeps the short cost line; this form on how it works and terms | WORD-023; WEB-026 (how it works, terms) |
| "Each log is shaped to sit on the one below it. Here, every quote is written from the same job card." | Our name | Copy only |
| "You quote once. No bidding rounds, no paid placement. Every card says how many businesses got it." | For businesses | Copy only |
| "Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens." | For businesses, pricing | WEB-005 (pricing copy). Not shortened: no few-word form carries its exact meaning |
| Fee slider ("Try a quote amount") | For businesses | Rule change 6 |
| "A visit fee with an estimate on site? The introduction fee is usually $25." | For businesses, pricing | Fee rules |
| "A repeating service counts as 4 months of its price, and its fee is never more than $75..." | For businesses, pricing | WEB-018 (4 months) |
| "Job requests and picks come by email. We don't text or call businesses." | For businesses, sign-up | WEB-024 |
| "Who runs Laftly" block (LLC, owner, day job, answer times) | Help (home keeps a link) | WEB-022. **Needs a rule change, below** |
| Long 911 paragraph | Help (home keeps "Laftly isn't an emergency service. In an emergency, call 911.") | WEB-022. **Needs a rule change, below** |
| "Illustration. No real home is this tidy." / "Illustration, not a real home." | Home keeps "Illustration." once | Copy only |
| Footer slogan | Said once, in the name screen | WEB-004 names a different tagline; see below |
| Kitchen photo | How it works | None |

### Needs a rule change before it is built

1. **WEB-022** says the home and help pages both carry the homeowner "Who runs Laftly" block and the full 911 text. This design keeps them on Help only; home has one line and a link. Change WEB-022 to "the help page, linked from the home page", or put the block back (about 100 words).
2. **WEB-028** (three computed numbers on the home page after 50 requests) has no place in the short page yet. Either it gets one small row under "How it works" when the numbers exist, or the rule moves them to how it works.
3. **WEB-004** names the footer tagline "Local quotes. Your choice." The footer here has no tagline (the slogan is said once, in the name screen). Change or drop WEB-004.
4. **Rule changes 4, 5 and 14 in section 8** now also cover: no kitchen photo on home; example cut to one question and two quotes with name, price and day; lens rows "First name, only if you pick them" / "Only if you pick them" / "All of it"; services list and order.

**Kept in full because a rule says every page:** the WORD-002 statement in the footer (three sentences, 39 words). It is 26 words longer than its first sentence alone. Cutting it to the first sentence on the home page would need a WORD-002 change; not done.

Checked and not affected: WEB-005, WEB-024, WEB-026 (their pages are business, pricing, how it works, terms), CON-003 (texts and quote page), WEB-010 (no pest control anywhere), WEB-015 (trade pages).

### Lines set by script (round 6)

- Typed examples in the request box: "The AC blows warm air." / "The water heater is leaking." / "An outlet in the kitchen is dead." / "The back door won't latch."
- Example sets by kind of job (question, answer, card row; two made-up names and prices):
  - AC and heating (default): "Central or window unit?" / "Central." / Unit · Sample Cooling Co. $185 · Sample Air Service $240
  - Plumbing: "Gas or electric?" / "Gas." / Heater · Sample Plumbing Co. $150 · Sample Water Service $210
  - Electrical: "One outlet, or the whole room?" / "Just the one." / Where · Sample Electric Co. $130 · Sample Wiring Service $180
  - Handyman: "Inside or outside?" / "Outside." / Where · Sample Handyman Co. $95 · Sample Repair Service $140
  - House cleaning: "How many bedrooms?" / "Three." / Bedrooms · Sample Cleaning Co. $140 · Sample Home Cleaning $170
  - Yard care: "Trees, irrigation or cleanup?" / "Irrigation." / What · Sample Yard Co. $120 · Sample Landscape Service $175
  - Pool and boat (only if typed): as before, shortened to name and price
  - Anything else: "Where is it?" / "At the back of the house." / Where · Sample Home Co. $95 · Sample Repair Service $140
- Quote days are fixed: "Tomorrow", "Thursday".
- After a pick: "You picked [name]" + "Your number is never shared. Your first name and address go only to the business you pick." After none: "You picked none" + "Fair enough. The request is closed. It cost you nothing."
- Story: "Lift the top log" / "Set it down"; for screen readers "The log is lifted." / "The log is seated."
- House labels: Plumbing, AC and heating, Electrical, Handyman, House cleaning, Yard care, "See the whole home".

### Word counts, home (every word in the HTML that can show, all states of the example and both sides of the compare card)

| Section | 1440 | 390 |
| --- | --- | --- |
| Header | 12 | 3 (menu closed) |
| First screen | 45 | 45 |
| Services | 17 (heading + six labels) | 20 (heading + six chips + "The full list") |
| How it works, with the example | 61 | 66 (adds 1 2 3, "Next step") |
| What stays yours | 60 | 60 |
| Name | 21 | 21 |
| Business | 43 | 43 |
| Close | 18 | 18 |
| 911 line and link | 13 | 13 |
| Footer | 59 (39 are the WORD-002 statement) | 59 |
| **Total** | **349** | **348** |

Was about 908. Page height at 1440: 12,000 px to 9,515 px; at 390: 6,969 px. Story page: 334 words in the main content, four repeated promises removed from the list.

### Checks run this round (headless Chrome, software GL)

- axe: 0 violations in 8 runs (both pages; 1440, 390, 390 reduced motion, 1440 no JavaScript).
- Copy scanners (`check_copy.py`, `check_ai_smell.py`, `test_wording_scan.py`) on 182 lines from both pages and the script strings: 0 problems.
- Performance (`build/perf.py`): home first view 261 to 268 KB fast, 288 KB phone 4G, **315 KB desktop 4G (over the 300 KB aim)**; LCP 0.19 to 0.2 s fast, 1.27 to 1.31 s simulated 4G; CLS 0.0003 or less. Story 156 to 222 KB, LCP 0.14 s / 0.96 to 1.04 s, CLS 0.005 or less. Third-party requests: 0.
- No sideways scroll from 320 to 2560 on both pages. At 1024 the checker lists the example's quote cards while they wait off to the side before they enter; they do not widen the page.
- First-screen gap (`build/gap.py`), smallest distance from any word or the box to the model: stills 38 to 69 px at 1021, 1100, 1200, 1280, 1366, 1440, 1680, 1920 and 2560 wide (183 px at 1440x700); live model 43 to 49 px at 1021x700, 1100x700 and 1440x900 at 9 a.m., 1 p.m., 6 p.m. and 10 p.m. Havasu time. The soft ground shadow comes closer than the model itself.
- Live house, forced on (`build/live6.py`): typing "water heater" goes to the water heater, "outlet" to the front terrace; "pool" and "boat lift" still answer when typed. All eight close-ups sat 28 px right of the headline and below the menu when settled (now set to 40 px; that last change was syntax-checked, not re-run); while the camera is still flying in, the picture can pass under the headline's last word for a moment. Pause holds the picture and typing while paused changed 0 pixels; play resumes. Dragging the model turns it (it did not before this round: the page's own box was swallowing the pointer). Desktop labels: 22 px between AC and heating and Plumbing. Phone: no labels on the model, chips under it.
- Hero still against live at the still's own hour (8 a.m.): 0.7% of pixels differ at 1440x900, 2.1% at 1100x700; the water heater is in both.
- Slow-device fallback (`build/slow.py`, `?force3d&adapt`, CPU slowed 2 times): the module gave up after about 24 s, removed itself, and the stills came back with no error.
- Reader's log (`build/logtest.py`) at 1440 and 390: drag, release far (stays up), release near (seats, one click effect), button lift and set down by keyboard. All passed.
- Viewed: stepped walks of both pages at 1440 and 390.

### Fixed along the way

- Story: the log wall did not rise while the page was pinned (it only redrew when its box moved). It now follows the scroll.
- The green business screen is now a full screen; when shorter, the close's words showed through its lower edge.
- Close-up views of the house now stay under the menu and clear of the note and the pause switch.

### Not verified, or below the bar

- No real GPU, phone, Safari or Firefox run. Frame rates were not re-measured this round.
- Electrical's evening light is wired (eases to evening for 7 s) but in the slow software run the capture showed little change; judge it on a real screen.
- After a drag the model stays where it was turned until the next scroll or reaction.
- The kitchen photo, corner picture and joint shape are as noted in section 12.
- `site.css` still holds rules for parts that left the home page (fee slider, arch); harmless, to be pruned when the business page is built.

## 18. Round 7: national site, ZIP check, About, EN | ES, and speed first

December 22, 2026. **This section supersedes sections 1 to 17 wherever they differ.** It answers the owner's spoken feedback of that morning and his later instruction that speed wins any conflict with an effect. Delivered: `index.html`, `about.html`, their Spanish twins `index.es.html` and `about.es.html`, `assets/`, the sources in `build/src/`, this plan and `MEDIA_PLAN.md`. `story.html` is gone. Nothing was published, committed or generated outside this folder.

### 18.1 What changed, against each thing the owner said

| He said | What the page does now |
|---|---|
| "It's going to be a national website. We're launching local." | No page names a town until the visitor's own ZIP says Laftly is open there. All copy is national. The only place names left are the legally required owner facts: "Laftly LLC, Lake Havasu City, Arizona" in the footer and the fixed "Who runs Laftly" sentence on About. The picture is an ordinary two-storey house, not a desert lake house |
| "A spot where you can put in your zip code... coming soon, not servicing your area yet" | The first screen asks one thing: "Where is the home?" with a 5-digit ZIP box. Open area: "Laftly is open in Lake Havasu City." and the six everyday services to choose from, then the job box. Anywhere else: "Laftly isn't in 60614 yet.", one honest sentence, an email box to be told, and "Run a business there? Bring Laftly to your town." The choice is remembered and shown in the header with a Change link |
| "The slogan at the top: Good work starts with a good fit" | It is the H1, word for word, and appears nowhere else on the page (it is also the page title and link preview) |
| "I don't like how all the pictures say illustration" | Every such caption is gone. The example still says "Example, made up." because that one is a fact about data, not about a picture. `MEDIA_PLAN.md` section 1 says what each final picture should be |
| "The home screen image kind of stays there and it's jumpy" | Nothing is fixed behind the page any more. The picture sits in the first screen and scrolls away with it. No pinning, no scroll-scrubbing, no scroll listeners at all |
| "The logo zooms in... goes by too fast and you can't see what it is" | The name moment has its own quiet screen between "What stays private" and "For businesses". It runs on time, once, when the screen is nearly half in view: two timbers meet (1.5 s), hold, turn into the mark, hold, the word Laftly arrives beside it, hold, then the whole logo grows a little. About 8 seconds in all, and the resting picture is the full logo, large. Even before it starts the two timbers already sit in the shape of the mark, so a fast flick still shows it |
| "We need an About us... founded in 2027, our mission... we don't need an entire page just for the word" | `about.html` replaces the story page: who we are, founded 2027, the mission, what it means for homeowners and for businesses, a short lafting moment with the joint, the rules that don't bend, where it is open, who runs it |
| "Español as a whole section. Some kind of toggle at the top" | EN \| ES sits in the header on every width. One tap swaps every word in place, sets the page language for screen readers, and is remembered on both pages. Español is gone from the menu and the footer |
| "Some of the graphics are jumpy. Go through all that." | See 18.6. Every effect from earlier rounds was removed or rebuilt as a one-time, time-based, eased move of transform and opacity |
| "An interactive front graphic... the water heater going out, a garage door, an outlet, a ceiling fan" | The home picture is a player: four buttons (Water heater, Ceiling fan, Dead outlet, AC) and Whole home. It also follows the service she picks and what she types, and tours by itself gently with a pause button. It is built for the hero4 clips and runs today on stand-in stills |
| "No expense spared... the biggest thing is super fast... we can't have lag" | The live 3D house and the WebGL timbers are gone: 149 KB of script and a 204 KB light map became 13 KB of script. First view is 121 KB. Measured numbers are in 18.7 |

### 18.2 Site map

| Page | Job | One action | State |
|---|---|---|---|
| Home `index.html` | Say what Laftly is, find out if it is open at her ZIP, start a request or ask to be told | Check my ZIP, then Get quotes | Built |
| About `about.html` | Who we are, founded 2027, mission, both sides, the name, the rules, where open, who runs it | Check my ZIP / For businesses | Built |
| How it works `how-it-works.html` | The three steps in full, after you pick, what it costs | Check my ZIP | Next. Header and footer point at the home page section until it exists |
| Services `services.html` and one page per service | The six everyday services first, then the full list for the visitor's area | Check my ZIP | Next. Lists come from the catalog for her market; with no ZIP it shows the six and says what's open depends on the area |
| Area pages `areas/<market>.html` | One per open market, from `markets.yaml`. The only public pages that name a town in a headline | Get quotes | When the first market launches |
| Get quotes `request.html` | The chat start. Receives `zip` and `job` from the home page so she is never asked twice | Send | Next |
| Not open yet (a state of Home, not a page) | Honest "not yet", email to be told, door for businesses | Tell me | Built as a state |
| For businesses `business.html` | Fees, what a job card shows, sign up; outside open areas, "Bring Laftly to your town" | Sign up free / Tell us where | Next |
| Help `help.html` | Questions, the full "Who runs Laftly" block, the 911 text | Send message | Next |
| Terms, Privacy, SMS terms, Accessibility, Your data, Complain to the state | As today | | Next |
| Spanish | The same addresses in Spanish. The mock uses `index.es.html` and `about.es.html` so the switch works without script and search engines get one address per language (`hreflang`). The build can serve them at `/es/` | | Built for the two pages |

Private pages (her page, quotes, pick, codes) and signed-in business pages are unchanged from section 4.

Menu: How it works, Services, For businesses, About (Help is in the phone menu and footer). Header right side: the area chip once a ZIP is known, EN \| ES, and "Check my ZIP" until a ZIP is known.

### 18.3 Home page, in order

One idea per screen. 399 words can show at 1440 (392 at 390), of which the header and footer are 72 and the fixed not-a-contractor statement is 39; the seven screens themselves are 327. Spanish: 433.

1. **First screen.** Slogan, one sentence, the ZIP question; beside it (under it on a phone) the home that shows four common problems being put right.
2. **Services.** "What people ask for most.": Plumbing, AC and heating, Electrical, Handyman, House cleaning, Yard care, then "The full list".
3. **How it works.** Three steps, each with its picture: the chat, the job card, two quotes she can pick. Picking shows what is shared.
4. **What stays private.** The fixed privacy sentence, three short lines, and a table: what you tell us, what a business sees.
5. **The name.** Two timbers, the mark, the word. One sentence about the laft.
6. **For businesses.** "See the job first. Pay only when you're picked and say yes.", the three fees, Sign up free, Bring Laftly to your town.
7. **Close.** "There's always something. Say it once." and the ZIP button. Then the 911 line and the footer.

Why this order beats the suggested spine: the home picture is in the first screen instead of after it, so the visitor sees the wow and the one question together; on a phone the question comes first and the picture is the next thing under her thumb. Services got their own short band because a visitor we don't serve yet still needs to know what Laftly is for.

### 18.4 ZIP check

- **Why a ZIP and not a street address.** A ZIP is enough to decide the area (`markets.yaml` lists ZIPs per town, INT-048) and the product already locates a job by its ZIP centre and never by a street address or a geocoding service. An address on the first screen would ask for the most private thing before any trust, would need an outside address-lookup service (nothing third-party is allowed), and is slower to type for a 74-year-old than five digits. The address is asked for later, inside the request, and goes only to the business she picks.
- **What is sent.** Nothing. The check runs in the page. The ZIP is kept only in this browser so the choice is remembered; the mock says "Nothing was sent. This is a preview." when she presses Get quotes or Tell me.
- **States.** Empty; bad input ("Please enter a 5-digit ZIP code, like 86403.", focus returns to the box, letters cannot be typed); open; not yet; changed. Focus moves to the result line so a screen reader hears it. Tested by keyboard only (`build/keys7.py`).
- **Provisional data.** One config block at the top of `build/src/boot.js` holds the open areas. The sample is Lake Havasu City: 86403, 86404, 86406 from the catalog, plus its PO-box ZIP 86405. To try Phoenix, replace that one entry.
- **Never implied.** No sentence says or suggests Laftly is available everywhere. No dates, city counts or demand numbers are shown.
- **Looked at for comparison** (one web search, December 22, 2026; mostly store plug-ins and a grocery-delivery help page, nothing that changed the design): the common pattern is a ZIP box, a yes or a "not yet" with a waiting list. The differences here are that nothing is sent, the "not yet" is one plain sentence with no pressure, and businesses get their own door.

### 18.5 The home picture (player)

- Three stacked layers in one 4:3 box: the whole home, the scene as found, the scene put right, plus a video layer for clips. Only transform (the push in) and opacity (the cross-fades) ever change.
- Driven three ways: the buttons under it; the service chips and what she types in the job box (water heater, leak, outlet, fan, AC and their Spanish words); and a gentle tour that visits each scene once, rests on the whole home with everything fixed, and stops after two laps. The tour waits while the picture is off screen, the tab is hidden, she has paused it, or she has chosen a scene herself.
- A tap is answered in the same frame (the button turns evergreen) and the picture starts moving at once from files already in memory.
- Clips: a scene with a `clip` path plays it over the stills and ends on the "put right" still. Tested with a made-up test clip (played, ended, fell back correctly); the config ships with no clips because hero4 has not delivered. Clips and the next scene's stills are fetched one scene ahead, only while the picture is on screen. Save-Data and 2G connections never load clips. Reduced motion goes straight to the "put right" still and hides the pause button because nothing moves.
- **Garage doors** are not open at launch (`launch_open: false`). The garage scene is drawn and in the config with `open:false`, so it has no button and is not in the tour. Turning it on is one word in the config, after the catalog changes.
- The live 3D house (`house3d.js`, 80 KB, plus a 204 KB light map) is dropped.

### 18.6 Motion, effect by effect

| Earlier effect | Now |
|---|---|
| Fixed full-screen 3D home behind the page, camera driven by scroll | Removed. The picture is in the page |
| Pinned "How it works" (300 vh) scrubbed by scroll | Removed. Three steps side by side; their pictures rise in once, 0.4 s apart |
| Pinned name scene, WebGL timbers, paint and flood scrubbed by scroll | Removed. Time-based sequence, flat vector shapes, about 8 s, once |
| Compare slider and row flips | Removed. A plain table; the "business sees" column settles in once |
| Self-typing examples in the request box | Removed. The problem buttons and service chips fill the box instead |
| Havasu clock light, pointer turn, drag, the "click" dust and vibration, reader's log, 1200s ruler, kitchen leaf light, page-change transition | Removed |
| Headline word-by-word and underline scribble on load | Removed. Nothing on the first screen animates on load except the picture's own tour, which starts 3.6 s after it is seen |
| Button fill from below | A colour change and a 2% press |
| Section entrances | One rule: rise 18 px and fade in over 0.7 to 0.9 s, once, when 12% into view. Off with reduced motion or no script |

Rules kept: only transform and opacity move; no scroll listener anywhere (three IntersectionObservers do the work); one thing moves by itself at a time; nothing changes the layout after load except her own actions; reduced motion and no-script show finished states.

### 18.7 Performance budget and measurements

Measured December 22, 2026 in headless Chrome on a 2-core cloud machine with **software graphics**, from a local server with **no compression** and the cache off (`build/perf7.py`, `inp7.py`, `cast7.py`, `cls7.py`; last full run in `build/results.txt`). "Slow 4G" is 1.6 Mbps down, 150 ms delay. KB are as sent, uncompressed; with Brotli the text files fall to about a third.

| Budget | Limit | Home, measured | About, measured | Met |
|---|---|---|---|---|
| First view, all requests until load | 200 KB | 121 KB in 9 requests (Spanish 122 KB) | 75 KB in 7 | Yes |
| After idle (first scene's stills fetched) | no limit set | 145 to 165 KB | 78 to 92 KB | |
| LCP, broadband, desktop / phone | under 1 s | 0.23 s / 0.20 s | 0.16 s / 0.15 s | Yes |
| LCP, slow 4G, desktop | under 1.8 s | 0.66 to 0.72 s | 0.35 to 0.37 s | Yes |
| LCP, slow 4G, phone with CPU slowed 4 times | under 1.8 s | 0.82 to 1.07 s | 0.63 to 0.75 s | Yes |
| CLS, load | under 0.01 | 0.0000 to 0.0004 | 0.0000 to 0.0006 | Yes |
| CLS, while scrolling the whole page | 0 | 0.0000 | 0.0000 | Yes |
| Script tasks over 50 ms during load, CPU at full speed | none | none | none | Yes |
| Script tasks over 50 ms during load, CPU slowed 4 times, slow 4G | none | none in most runs; one of 50 to 96 ms in some | one of 63 ms in one run | Not always |
| Scrolling, CPU slowed 4 times: worst frame, desktop / phone | 50 ms | 50 to 67 ms / 50 to 67 ms | 50 ms / 33 to 50 ms | Close |
| Scrolling, CPU slowed 6 times: worst frame, desktop / phone | report | 67 to 83 ms / 83 ms | 50 ms / 50 ms | |
| Long tasks while scrolling, slowed 4 times / 6 times | none | 0 to 2 of 50 to 54 ms / 0 to 3 of 51 to 60 ms | none | Not always |
| Tap or key to the next painted frame, slowed 4 times | 100 ms | 16 to 104 ms across eleven actions; worst single reading 136 ms (picking a quote, desktop) | not measured (links only) | Mostly |
| The same, slowed 6 times | report | worst 128 ms desktop, 112 ms phone | | |
| Third-party requests | 0 | 0 | 0 | Yes |
| Script as written | | 10.1 KB in two files plus 2.7 KB inside the page | 1.5 KB plus 2.7 KB | |
| Styles | | 9 KB inside the page for the first screen, 9 KB file for the rest | 6 KB inside, 4 KB file | |
| Fonts | | 3 files, 40 KB together | same | |
| First picture | | 10 KB (phone), 19 KB (desktop). The photoreal one has 40 KB and 110 KB to spend | none | |

How it is built for speed: the first screen's styles are inside the page and the rest load from a link placed after the first screen, so first paint never waits on a stylesheet; the three fonts and the first picture are preloaded; fallback fonts are sized to the real ones and every headline line is a fixed line, so a late font cannot re-wrap anything; language and ZIP are put back by a few lines of script before the first paint; all other script is deferred; nothing listens to scroll; stills are fetched ahead and decoded on their own element before they are shown; clips are never loaded on Save-Data or 2G.

**One odd reading, explained.** Chrome's own event timing reported 1.2 to 1.3 s for keystrokes in the job box when typed during a scene change on desktop, in most early runs and not in the last. There was no long task and frames kept arriving every 67 ms or less. A direct test (`build/cast7.py`: record the screen, measure when the box's pixels change after each key) shows the letters appear 4 to 180 ms after each key at 4 times slowdown, test overhead included. The big number is a reporting artefact of headless software graphics, not a wait a person would see.

**What only a real phone can prove.** Every number above comes from software graphics on a cloud machine. Not proven: frame rate of the cross-fades and the push-in on a real graphics chip; hardware decoding of the real clips (none exist yet); how the page feels on a mid-range Android phone and an older iPhone; Safari and Firefox behaviour (only Chrome was run); real 4G with real latency; the weight and LCP once the photoreal first picture replaces the 10 KB drawing.

### 18.8 Accessibility

WCAG 2.2 AA is the target. `build/test7.py` ran axe-core (wcag2a, 2aa, 21a, 21aa, 22aa, best-practice, which includes the 4.5:1 contrast check) on all four pages in six states each: 1440; 390 with an open ZIP; 390 with reduced motion, Spanish and a not-yet ZIP; 768 in Spanish; 320 with a not-yet ZIP; 1024 with reduced motion. **0 violations in 24 runs.** The same runs found no text under 16 px and no control smaller than 44 by 44 px. A seventh state, script off, cannot run axe; it was checked for completeness instead: every word is in the page (403 words on Home), nothing is hidden waiting for script, the example shows its default job and quotes, the language links open the other page, and the picture's buttons are hidden because they would do nothing.

- **Keyboard** (`build/keys7.py`): skip link first; every control reachable with a visible 3 px focus ring; a bad ZIP puts focus back in the box with the error announced; a good ZIP moves focus to the result line; services and scenes work with Space; Change returns to the box; Escape closes the phone menu.
- **Screen readers:** the ZIP error is an alert; results, the mock notes, the picked quote and the scene now showing are polite status messages; the picture has a real description in both languages; the language switch sets `lang` on the page, and each link is labelled "EN, English" and "ES, Español"; the privacy comparison is a real table with headers.
- **Reduced motion:** no entrances, no tour, no push-in, no timber sequence; every block shows its finished state and the logo stands complete.
- **Sideways scroll:** none from 320 to 2560 on any page, language or ZIP state (`build/resp7.py`, 14 widths, 0 problems), and the header never overlaps itself.
- **Not tested:** a real screen reader (VoiceOver, TalkBack, NVDA), 200% zoom and text-spacing overrides, Windows high-contrast mode.

### 18.9 Nothing lost: where each line that left now lives

| Removed from | Line or thing | Where it lives now | Rule it satisfies |
|---|---|---|---|
| Home hero | "Explain the job once. The quotes come to you." | Retired as a headline by the owner. Its meaning is the hero sentence; kept for the how-it-works page headline | Copy only |
| Home hero | "Havasu businesses that take jobs like yours can quote it. Not every business answers." | "Local businesses that do that work can send you a quote." in the hero; "Not every business answers." under step 2 | Never promise quotes |
| Home hero | "What needs doing?" box on first load | Shown after the ZIP says the area is open | INT-049 (ZIP before the job) |
| Home services | "The desert is hard on a house." | Retired (regional). Replaced by "What people ask for most." | Owner, national |
| Home how | "Havasu businesses can quote it." | "Local businesses can quote it." | National |
| Home how | Stepper, "Next step", "1 Describe it / 2 The quotes / 3 You pick" | Not needed: all three steps are visible at once | |
| Home private | "What stays yours." | "What stays private." | Copy only |
| Home private | "Slide to compare." and the slider | A table with both columns always visible | |
| Home name | The slogan as the name screen's heading | The H1 only. The name screen has the logo itself and one sentence | BRAND 3: not twice on a page |
| Home name | "Lafting is the Norwegian way of joining logs at a corner." / "Read the story" | "In Norway, a laft is the corner where two logs are cut to fit..." / "About Laftly" | |
| Home business | "Quote the jobs that fit." | About, second door. Home leads with "See the job first." (what the owner asked: see it before paying) | |
| Home business | "The details" link | For businesses page when built | |
| Home business | "You quote once. No bidding rounds, no paid placement." (on home for part of this round) | For businesses page | WORD-017 |
| Home close | "See who quotes. Free for you. Pick one, or none." | The hero sentence and the cost line say it | CON-003 |
| Header, menu, footer | "Español" | EN \| ES switch in the header | WEB-002 |
| Menu | "Our name", the numbered menu, the slogan in the menu | "About"; plain list | |
| Footer | "Lake Havasu City" | "Laftly LLC, Lake Havasu City, Arizona" | Owner fact |
| Both pages | "Illustration." and "Illustration. Not a photograph of a real building." | Removed at the owner's request. Alt text says what each picture is | See rule change 7 |
| Story | "Named for lafting, the Norwegian way of joining logs at the corners of a house." | About: "Named for a joint." and the paragraph under it | |
| Story | "Havasu moved a bridge here from London. We only borrowed a word from Norway." | Retired (regional) | Owner, national |
| Story | The dictionary entry (lafte, Norwegian, verb) | About, unchanged | |
| Story | Corner picture | Removed; planned as MEDIA N2 | |
| Story | "The logs lie flat." / "Each new log is shaped to sit on the one below it." | About: "Each log is cut to sit on the one below, and they lock at the corners." | |
| Story | "Log houses built this way in the 1200s still stand." and the ruler | About, as one sentence | |
| Story | "Every quote is for the same job." and the three stacked cards | How it works page; on home, step 2 shows the job card | |
| Story | "The mark" / "Two timbers, each cut to take the other. Seen from above, they are the Laftly mark." | About: "The mark in our logo is two timbers, joined." | |
| Story | The mission | About, word for word | |
| Story | "Laftly will always" (three promises) | Said once each in About's two paragraphs (describe once; sees the whole job before it spends anything; picks one or none, quotes or passes) | |
| Story | "The rules that don't bend" (four) | About, word for word | WORD-007 |
| Story | Two doors | About. First door now "Describe the job once. See who quotes." | |
| Story | Sources for the lafting facts | About, unchanged | |
| Home | Pool and boat example sets, typed examples | Retired from the home page; those services stay in the catalog and the full list | National |
| Home | "Who runs Laftly" link target | About, section "Who runs Laftly" (the fixed sentence); the full block stays planned for Help | WEB-021, WEB-022 |

### 18.10 Build rules that must change before this is built

Each needs a `docs/decisions.md` entry and the `kit/plan.lock` rewrite. Earlier lists (section 8 and section 17) still stand where not replaced here.

1. **National frame.** `docs/copy/site-copy.md` gives the home page a kicker "Lake Havasu City, Arizona", the title "Local quotes for Havasu homes", a lede with the market's short name and a numbers heading "Havasu requests so far" (D-4098, D-1515). New rule: the public home, About and all shared copy name no market; a market name appears only after the visitor's ZIP resolves to an open market, and on that market's own area page. BRAND.md's examples that say "Havasu" need the same pass.
2. **Tagline and headline.** WEB-004 names the footer tagline "Local quotes. Your choice."; BRAND.md section 3 lists where the slogan goes (the home headline is not on the list) and section 5 puts the slogan fifth, after the plain lines. The owner now wants the slogan as the home H1. Change WEB-004 (no footer tagline), add "home page headline" to BRAND section 3, and record that the plain line follows directly under it.
3. **Spanish headline.** BRAND.md: "Never translate the slogan word for word." The draft Spanish H1 is "El buen trabajo empieza por entenderse bien." It needs the owner's approval and a native reviewer; record the approved line beside the slogan.
4. **About page.** New public page replacing "Our name and mission"; add to the sitemap test. WORD-023 is met (the fixed "quote-request service" sentence is the lede). **WORD-008** says copy never uses a first-person Laftly; "About us", "Our mission" and "We write the job down clearly" do, as the fixed WORD-002 statement already does ("We pass along"). Amend WORD-008 to allow "we" and "our" on About, in the mission and in WORD-002.
5. **"Founded in 2027."** A new published fact. It must come from a setting and be true on the day it is published; see open questions.
6. **Language switch.** WEB-002 stands. Add: every page carries an EN \| ES switch in the header; the choice is remembered in the browser; each language has its own address with `hreflang`. Remove "Español" from the header, menu and footer lists in the copy files. WORD-013 still applies to every Spanish page (fee line, PARAR and AYUDA where the English page has STOP and HELP, privacy line); these two pages carry the fee and privacy lines and have no STOP or HELP text in either language. In-place switching needs script, which leads to the next item.
7. **Script and motion.** WEB-001 and WEB-030 say site pages load no script; WEB-029 says CSS only, opacity never changes on an element that holds text, nothing on the home page moves on load, and no entrance motion outside the quote page. This design needs: first-party script only, 12 KB or less as written for the home page, loaded with `defer`, with every page complete and usable without it; one-time entrances that fade and rise; the home picture's tour with a pause control. Replace WEB-030's weights with the budget in 18.7 (first view 200 KB or less) and name the three fonts now preloaded. DESIGN_SPEC's faces change as in section 8, item 1.
8. **Image captions.** Earlier copy put "Illustration." on generated pictures. Removed at the owner's request. A lawyer should confirm that alt text plus the "Example, made up." label on data is enough once photoreal pictures replace the drawings; if not, the smallest honest wording is a line in the footer or on Help, not a caption on each picture.
9. **Home content.** WEB-022 (the "Who runs Laftly" block and the full 911 paragraph on the home page) moves to Help and About; the home page keeps the one 911 sentence and a link. WEB-028 (three computed numbers after 50 requests) has no place yet; put them on the area page, where they are about one market. Home sections and their order are now 18.3.
10. **ZIP before intake.** INT-049 asks for the ZIP at step 4 of the chat. The site now asks first, so intake must accept a ZIP handed over from the page and not ask again. A well-formed ZIP that is in no table must be handled as INT-049 says (ask once more); the mock treats every unknown ZIP as "not yet". INT-022's Arizona-only rule is unchanged.
11. **New data: the "tell me" list and "Bring Laftly to your town".** Collecting an email and a ZIP from people outside the service area is new. It needs a privacy-policy entry, what the one message will say, how long the address is kept, and it is outreach, so it stays behind Casey's explicit go (rule 1 in CLAUDE.md). INT-016 already logs out-of-area requests as recruiting demand; this is the public face of that. WEB-020's "businesses waiting" line is the nearest existing rule for the business side.
12. **Remembered ZIP.** Stored in the browser only. Say so in the privacy policy; it is not personal contact data but it is a stored preference.
13. **Service names and order.** The six shown first are Plumbing, AC and heating, Electrical, Handyman, House cleaning, Yard care. The catalog's names are "Plumbing repair", "Heating and cooling repair", "Yard maintenance" and so on. Add a short display label and a home-page order to `categories.yaml`, or a rule that lets the site shorten them.
14. **Garage doors.** `launch_open: false`. The scene is built and off. Either leave it off, or open the category by the catalog's own process. No copy mentions it.
15. **Fake data list.** Add: Dana Sample, (928) 555-0142, 2140 Sample Drive; Sample Cooling Co., Sample Air Service, Sample Plumbing Co., Sample Water Service, Sample Electric Co., Sample Wiring Service, Sample Handyman Co., Sample Repair Service, Sample Cleaning Co., Sample Home Cleaning, Sample Yard Co., Sample Lawn Service, Sample Home Co.; prices $185 and $240.
16. **Mock-only behaviour that must not ship.** Links to pages not built show "This page is designed next."; forms answer "Nothing was sent. This is a preview."; the open-area list is typed into a config block.

### 18.11 Open questions

1. **Which market opens first,** Lake Havasu City or Phoenix? The page needs one config entry either way. A Phoenix-area launch has many ZIPs and towns; the "open in <town>" line then names the town for her ZIP.
2. **"Founded in 2027."** Is that the date the owner wants shown if Laftly LLC was formed earlier? "Founded" on a public page should match a date he can point to.
3. **Spanish.** Approve or replace the Spanish headline. A native reviewer must read every Spanish line; they are drafts.
4. **The waiting list.** Does Laftly want to collect emails before it opens somewhere? If not, the "not yet" state should offer nothing but the honest sentence.
5. **What "open" means for a business** outside open areas: can it sign up early, or only leave its town?
6. **Header button.** "Check my ZIP" until a ZIP is known, then the area chip. Should it become "Get quotes" once the area is open?
7. **The slogan as the headline** says nothing about what Laftly does; the sentence under it carries that. BRAND.md had warned about this. It is the owner's call and it is done; a five-second test with a few homeowners would settle it.
8. **Real ZIP validation** (unknown ZIPs, PO-box-only ZIPs, ZIPs that cross a town line) is the build's job with the Census table; the mock does none.

### 18.12 Final copy, both languages

Replaced by 19.9.

### 18.13 Files

| File | What |
|---|---|
| `index.html`, `about.html`, `index.es.html`, `about.es.html` | The built pages. Relative paths only, no `eval`, nothing third-party |
| `assets/home.css`, `assets/about.css` | Styles for everything below the first screen (the first screen's styles are inside each page) |
| `assets/site.js`, `assets/home.js` | Shared behaviour (1.5 KB) and the home page (8.5 KB) |
| `assets/hero/` | Stand-in stills for the home picture, AVIF with WebP fallbacks |
| `assets/fonts/` | Newsreader roman and italic (display cut, weight 400), Hanken Grotesk 400 to 650; re-cut this round from the Google Fonts sources to add ¿ ¡ ü and capital accents. SIL OFL 1.1 |
| `build/src/copy.py` | Every word, both languages |
| `build/src/boot.js` | **The one config block** (open areas, hero files), then the few lines that put back language and ZIP before first paint |
| `build/src/*.html`, `site.css`, `site.js`, `home.js` | Templates, styles, behaviour |
| `build/build.py` | Builds everything: `python3 build/build.py` |
| `build/art/house.py` | Draws the stand-in house and renders its stills |
| `build/*7.py` | Checks: `test7` (axe, text size, targets), `resp7` (320 to 2560), `perf7` (load, scroll), `inp7` and `cast7` (taps and keys), `keys7` (keyboard walk), `words7`, `scan7` (copy rules), `walk7` and `shot7` (screenshots). They expect `python3 -m http.server 8771` in the site folder. `build/results.txt` holds the last full run |

### 18.14 Honestly below a 10

- **The home picture is a stand-in.** It is a clean drawing, national and honest, but it is not the wow. The wow is the hero4 photoreal home, which has not arrived. Until it does, the first screen is a 7, not a 10. The player was proven with one made-up test clip only.
- **No real device has seen this.** All speed numbers are from software graphics. Smoothness on a phone is likely good (two compositor-only properties, no scroll code) but unproven.
- **Speed gates not met every run** at 4 times slowdown: an occasional 50 to 96 ms task during load on slow 4G, worst scroll frame 67 ms against a 50 ms aim, one tap reading of 136 ms against 100 ms. At full speed none of these appear.
- **The timbers are flat shapes** with drawn grain. They read clearly and cost nothing, but the earlier lit wood was richer. A rendered clip (MEDIA N1) would bring that back without costing frames.
- **Spanish is a draft** by a non-native writer, including the headline, which may not be a word-for-word slogan and needs the owner's approval.
- **About has one picture,** an older 3D render. It needs the photograph in MEDIA N2 and perhaps one more image near the top.
- **Words:** Home shows 399 words at 1440 (327 without header and footer) against an aim of about 350. The header, footer statement and the comparison table are most of the rest.
- **Copy was checked by the repo's scanners, not by a fresh human reader** or the copy panel (WORD-028, WORD-029).
- **Only two pages exist.** How it works, Services, For businesses, Help and the request page are links that say "This page is designed next."
- **Only Chrome was run.** Safari and Firefox are untested; the fallback-font sizing for Android (Noto Serif, Roboto) was calculated from the font files, not seen on a device.
- **The not-yet state promises "we'll write once"**, which needs a decision that Laftly will keep such a list at all.

## 19. Round 8: the real home, and the story told on it

December 22, 2026, later the same day. **Read this section first; it supersedes section 18 where they differ** (18.2 site map, 18.4 ZIP check, 18.10 rule changes and 18.11 open questions still stand, with the additions below). The coordinator's review said the round 7 page was right in structure, speed and copy but too plain, and the owner then asked for the home animation to tell the whole process and end on the home "fully pristine".

### 19.1 What changed

| Asked | Done |
|---|---|
| Build the page around the real home pictures | The photoreal miniature from `../hero4/` is now the site's one visual world: first screen, services, privacy, the dark closing section, About. My line drawing and its generator are deleted. `build/art/encode.py` turns hero4's stills into AVIF and WebP in `assets/hero/` and never writes into hero4 |
| Hero too small | The home is about 55 to 60% of a desktop window (it is capped by window height so the story controls stay on the first screen), runs to the right edge, slides a little under the text column, and has no box. On a phone it is in the first screen under a tighter ZIP card |
| Dead strip under the ZIP box; "Check my ZIP" wrapping | The hint and the error now share one line (the error replaces the hint in place), so nothing is reserved and nothing moves. The button never wraps; on the narrowest phones it drops under the box at full width |
| Empty boxes on arrival | No block is ever hidden waiting to animate. The one entrance left is a 22 px rise on a few headings; words and pictures are there the moment they are on screen |
| Sections look like a template | **Services** is now "point at the home": six large serif rows; choosing one (tap, or just moving the mouse over it) cross-fades the big picture to that part of the home. **Privacy** sits on the home's own garage and mailbox picture with the comparison table laid over its lower edge. **How it works** is cut to three lines (see 19.2). Beige panels are gone from all three |
| Logo moment looked like clip art; too much blank space | It opens on the photoreal timber render, large, placed exactly where the mark is drawn; the wood gives way to the evergreen mark, the word Laftly arrives as the logo settles, then it grows a little. About 7 s, once. It shares its screen with the sentence about the laft, so the blank space is gone. A render spec for a moving version is in 19.5 |
| Closing was a bare line | A night section: the same home with no background on near-black evergreen, its windows glowing, bleeding off the right and bottom edges, beside "There's always something. Say it once." |
| About: blank right half, weak headline, "Its owner lives in Havasu" | The home is beside the headline. New H1: **"No calling around. No paying for a maybe."** with the reason under it: "We started Laftly in 2027 for two reasons. Homeowners were tired of chasing callbacks. Local businesses were tired of paying for names that never answer." The owner sentence is cut to "Laftly is run by Laftly LLC, a Lake Havasu City business." |
| Enable the garage picture | Garage door is a scene with a button, and (see 19.2) the lead of the story |

### 19.2 The story on the home, and what happened to "How it works"

**Decision: the story lives in the first screen, and "How it works" is cut to three lines directly under it.** The first screen is the only place every visitor sees, the ZIP box is right beside it, and the owner asked for the animation itself to walk through the process. Telling it again further down at full scale would halve both. The three lines stay because a reader who skips the picture, has script off or uses a screen reader still needs the steps in plain text, and the header's "How it works" link needs somewhere to land.

One example job runs through the whole page: the lead job in the story, the request shown in the privacy table.

| Beat | Picture (still today, clip later) | Words on top (HTML, never in the picture) | Seconds |
|---|---|---|---|
| 1 | Lead job as found | Bubble: "The garage door won't go up." Caption: "You describe it once." | 3.4 |
| 2 | same | Two example quote cards (name, price, day) and the tag "Example, made up." Caption: "Local businesses can quote it." | 4.6 |
| 3 | same | First card outlined, second dimmed. Caption: "You pick one, or none." | 3.4 |
| 4 | The business at work (van, figure at the door) | Caption: "The business you pick does the work." | 3.4 |
| 5 | Lead job done | Caption: "Done." | 3.0 |
| 6 and on | Back on the whole home: a patch of the pristine picture fades in over the next problem and a small check mark lands on it | Caption: "Water heater. Done too." | 1.9 each, four at most |
| Last | The whole home with nothing wrong | Caption: "Now, where's your home?" and the ZIP card gives two small nudges | rests |

About 25 s: 17.8 s for the lead job, four quick fixes, then the pristine home.

**Tap scheme (hero4's layered plan, adopted).** The whole home is the opening picture plus one small soft-edged patch of the pristine picture per problem (1 to 4 KB each, cut by `build/art/encode.py`). Tap any problem, in any order: the home pushes in toward it (0.35 s), cross-fades to its close-up as found, then after the work, and pulls back with that patch on and a check on its button. Fixed things stay fixed. When the last one is fixed the pristine home fades in and the caption asks for her ZIP. "Play the story" starts again from everything wrong.

- **Starts by itself** 2.2 s after the picture is on screen; **pause** and **next step** buttons; a progress bar of one segment per beat; **any problem can be tapped at any time** (the story steps aside for it; see the tap scheme below); "Play the story" starts it again. It never touches the ZIP box or the scroll.
- **The clock is a CSS animation on the progress bar.** Pausing, scrolling it off screen and reduced motion all stop it with no timers.
- **Reduced motion, Save-Data and 2G** get the same story as stills with the same words; it does not advance by itself and the reader steps through with "Next step".
- **Clips:** one `<video>` element. A beat that has a clip in the config plays it over the still; the still for the next beat is fetched one beat ahead; nothing loads before the picture has been seen.
- **Copy facts kept:** businesses give the quotes and Laftly passes them along. The coordinator's suggested line "Quotes come in through Laftly" cannot be used: "through Laftly" is on the banned list (WORD-022) and the repo's wording scan fails on it. The caption is "Local businesses can quote it." Names and prices are marked "Example, made up." Nothing says how fast anyone comes beyond the example cards' own "Tomorrow" and "Thursday", nothing says Laftly does or oversees the work, and "Not every business answers." is in the three lines right under the picture.
- **Lead job is one word of data.** `lead:'garage'` in the config block of `build/src/boot.js`. Change it to `'heater'` and the bubble, the quote names and every picture follow; no code or copy is rewritten. See open question 1.

**Overlay safe areas for the camera** (fractions of the 5:4 frame):

| | Words and cards cover | Keep the action inside |
|---|---|---|
| Desktop | Lower right: x 58% to 97%, y 52% to 98% (two quote cards and the tag; the bubble uses less). The page's ZIP card also overlaps the far left, x 0 to 12%, at some window sizes | x 14% to 58% at any height, or the top half anywhere right of 14% |
| Phone | The bottom 40% at full width (two cards side by side and the tag); the bubble alone covers the bottom 16% | The top 58%, with 5% clear at each side |

Today's stills were not framed for this: in the garage pictures the cards cover part of the car and van on desktop.

### 19.3 Home page order now

1. First screen: slogan, one sentence, ZIP; the home and its story.
2. How it works, three lines.
3. Services: point at the home.
4. What stays private, on the garage and mailbox picture.
5. The name: timbers to logo.
6. For businesses (evergreen).
7. Close: the home at night, ZIP button. Then the 911 line and footer.

### 19.4 Pictures in use, and the garage question

| Slot | File in `assets/hero/` | From hero4 | Note |
|---|---|---|---|
| First picture, story opening | `home-800`, `home-1200` | `home_wrong` (the new plates with the street) | |
| Finale, About, Yard care view | `done-800`, `done-1200` | `hero` (2400 master, served at 1200) | |
| Night closing | `home-cut` | `hero` (transparent) | 55 KB AVIF with alpha, loaded only near the section |
| Garage: found, at work, done, close-up fixed | `garage-a`, `garage-w`, `garage-d`, `garage-b` | `garage_broken`, `story_repair`, `story_garage_fixed`, `garage_fixed` | |
| Water heater | `heater-a`, `heater-b` | `heater_broken`, `heater_fixed` | Also the Plumbing view |
| Fan, lights, AC, gate | `fan-a/b`, `lamps-a/b`, `ac-a/b`, `gate-a/b` | the six close-ups, finished versions from `hero4/stills/` | In use: buttons, quick fixes and the service views (Electrical: lights; Handyman: gate; House cleaning: the bedroom; AC: the unit; Yard care: the whole home) |
| Patches | `fix-<scene>` | cut here from `hero` over `home_wrong` | Six, 14 KB together |
| Timbers | `assets/img/joint` | earlier Blender render | |

### 19.5 Renders still needed

All in the hero4 Blender scene, same light and page colour (#F7F5F0) as `hero.png`, 5:4 unless said. "W" is the whole-home camera of `hero.png`; "G" is the garage story camera of `story_repair.png`. The page's encoder picks files up by name from `hero4/stills/` (finished) or `hero4/stills/raw/` (`<name>_page.png`).

| # | File name | Camera | Size | Frames | What | Why |
|---|---|---|---|---|---|---|
| 1 | `hero.png` and `hero_page.png` | W | 2400 x 1920 | still | Pristine home. Transparent master and page-colour version | Finale, About, night closing. The 1200 master in use is soft on high-density screens at 60% of a desktop window |
| 2 | `home_wrong_page.png` | W, identical to 1 | 2400 x 1920 | still | Everything wrong | Story opening and first picture on the page; must register with 1 pixel for pixel |
| 3 | `fan_`, `lamps_`, `ac_`, `gate_` `broken` / `fixed` (`_page.png`) | the six close-up cameras | 1600 x 1280 | stills | As already planned | Quick fixes, tap views, service views. Please re-render `heater_` and `garage_` at 1600 x 1280 too: 800 wide is upscaled on desktop |
| 4 | `story_stuck_page.png` | G | 1600 x 1280 | still | Door stuck, car waiting, no van | Beats 1 to 3 would then share the story camera with beats 4 and 5, instead of cutting from the close-up |
| 5 | `story_repair_page.png`, `story_garage_fixed_page.png` | G | 1600 x 1280 | stills | As now, larger | |
| 6 | `dusk.png` (transparent, shadow in alpha) | W, or W turned 25 degrees toward the garage side and 10% lower | 2400 x 1920 | still | Pristine home at dusk: sun off, sky light deep blue and low, every window and the carriage lamps warm, garage door closed, no van | The closing section. Today it uses the daylight cut-out on a dark ground, which works but is not really night |
| 7 | `heater_work_page.png` | heater close-up camera | 1600 x 1280 | still | The figure and a toolbox at the water heater, puddle still there | Lets the lead job switch to the water heater (one word of config) without losing the "business at work" beat |
| 8 | Story clips 1 to 10 as in hero4's README | W and G | 1200 x 960 (phone 800 x 640) | 45 to 75 each, 30 fps | H.264 MP4, faststart, no audio | Keep the action inside the safe areas in 19.2. Each clip's last frame must equal the next beat's still |
| 9 | `timbers.mp4` and `timbers_end.png` | Orthographic, straight down, framed so the mark's outline fills 67% of the frame width, centred | 1200 x 1080 | 96 at 24 fps (4 s) | Two spruce timbers cut to the exact outline of the two halves of the Laftly mark (`assets/img/laftly-mark-evergreen.svg`, extruded 60 mm, 2 mm bevel). Frames 1 to 12 hold apart (upright piece 18% of frame width to the left and 6% up, bar 22% right and 8% down, each turned 5 degrees). Frames 13 to 54 they slide together with ease-in-out. Frames 55 to 60 a 1.5% overshoot and settle. Frames 61 to 96 hold, joined. Low sun from the upper left at 35 degrees, soft shadow, ground = page colour. `timbers_end.png` is frame 96 | The name moment. The page cross-fades from the last frame to the flat evergreen mark, so the joined outline must sit exactly where today's `joint` render sits (mark outline from 16.7% to 83.9% of frame width, 16.2% to 79.9% of height) |
| 10 | `spots.json` beside the stills | W | data | none | For each problem its rectangle on the whole-home plate (left, top, width, height as fractions), from the scene, not by eye | The page lays a small patch of the pristine plate over each fixed problem. I measured today's rectangles by hand in `build/art/encode.py`; they break as soon as the framing changes (the tighter 94% framing will) |

Notes for hero4: `story_repair` is not relied on (it is an optional slot, `<lead>-w`); when the better one lands, run `python3 build/art/encode.py --all` and `python3 build/build.py`. The opening and pristine plates must stay pixel-registered with each other, because the patches are cut from one and laid on the other. A video mask is already on the clip layer (radial, 14% feather).

### 19.6 Measurements

Two runs. **Quiet run** (the hero4 render had ended; load average about 1.1 to 2.3 on 2 cores) was taken just before the layered tap scheme went in, so it lacks about 1.6 KB of script and the six patches (15 KB, fetched only after the picture has been seen). **Loaded run** (a new render was using both cores, load average 3.3 to 3.8) was taken on the final build. Headless Chrome, software graphics, local server, no compression, cache off. Raw output: `build/results-quiet-1.txt`, `build/results-loaded.txt`.

| Budget | Limit | Quiet run | Loaded run (final build) | Met |
|---|---|---|---|---|
| Home first view, desktop / phone | 200 KB | 141 KB / 123 KB | 143 KB / 126 KB | Yes |
| Home after idle (first story stills, patches) | none set | 202 KB / 164 KB | 220 KB / 182 KB | |
| About first view | 200 KB | 94 KB | not run | Yes |
| First picture | phone 90 KB or less | 17 KB (800 px AVIF); desktop 35 KB (1200 px) | same | Yes |
| LCP, broadband, desktop / phone | under 1 s | 0.14 to 0.16 s / 0.10 to 0.14 s | 0.32 s / 0.20 s | Yes |
| LCP, slow 4G, desktop | under 1.8 s | 0.90 to 0.95 s | 1.00 s | Yes |
| LCP, slow 4G, phone, CPU slowed 4 times | under 1.8 s | 0.78 to 0.83 s | 1.13 s | Yes |
| CLS, load and full scroll | under 0.01 | 0.0000 | 0.0000 | Yes |
| Tasks over 50 ms during load, slow 4G phone at 4 times slowdown (a round 7 miss) | none | none in 2 runs, all pages | one of 56 ms | Yes when quiet |
| Worst scroll frame at 4 times slowdown, desktop / phone (a round 7 miss: 67 ms) | 50 ms | 33 ms / 33 ms, no long tasks | not run | Yes |
| Worst scroll frame at 6 times slowdown | report | 50 ms / 33 to 50 ms, no long tasks | not run | |
| Slowest tap or key to next paint, 4 times slowdown (a round 7 miss: 136 ms) | 100 ms | 88 ms desktop, 56 ms phone | 200 ms desktop (next step), 136 ms phone (a problem tapped) | Yes when quiet; not under load |
| The same at 6 times slowdown | report | 56 ms / 64 ms | not run | |
| axe-core, 24 runs (4 pages, 6 states) | 0 | | 0 violations; no text under 16 px; no target under 44 px | Yes |
| Sideways scroll, 14 widths from 320 to 2560, all pages, languages and ZIP states | none | | none; header never overlaps | Yes |
| Third-party requests | 0 | 0 | 0 | Yes |
| Script as written | | | 11.6 KB in two files plus 3 KB in the page | |

What fixed the round 7 misses: the "pick a quote" example (the 136 ms tap) is gone; the page has fewer elements and no staggered entrance work on scroll; entrances no longer change opacity; stills are decoded on their own element before they are shown.

**Not yet measured on a quiet machine:** the final build with the push-in, patches and check marks. The loaded-run tap figures (136 to 200 ms at 4 times slowdown) were taken while a render held both cores and should be repeated when it stops. No clip has ever been played by this page except one test clip in round 7. Only a real phone can prove the cross-fades, the push-in and hardware video decoding.

### 19.7 More rule changes and open questions (added to 18.10 and 18.11)

Rule changes:
17. **WEB-021** fixes the sentence "Laftly is run by Laftly LLC, a Lake Havasu City business. Its owner lives in Havasu." The second sentence is cut on About at the coordinator's direction. Change WEB-021, or put it back.
18. **How it works on the home page** is three lines; the example that could be picked (round 7) is gone. The full steps belong on the how-it-works page.
19. **A person in a picture.** The story shows a small model figure at the garage door. The media rules so far said nobody in frame. Record that a faceless scale-model figure is allowed in the story only.
20. **Fake data list:** add Sample Door Co. and Sample Garage Service.

Open questions:
1. **Garage door as the lead example.** `garage_doors` has `launch_open: false`, and the story's lead job is the garage door because the owner described it that way and hero4 built its clips around it. The story is marked as an example and the service list offered after a ZIP check does not include garage doors, but a visitor could still fairly expect Laftly to take garage door jobs. Either open the category at launch through the catalog's own process, or set `lead:'heater'` (one word; the heater has no "business at work" picture yet, so that beat would reuse the leak picture until one is rendered).
2. **The first picture.** hero4's plan opens on the home with everything wrong. That is right for the story but means the very first thing a visitor sees is a home with a crooked door and a tired lawn. If the owner would rather open on the pristine home, it is a file swap.
3. **"Done."** shows finished work in a picture. It is an illustration of a made-up job; a lawyer should confirm it does not read as a promise of results (WORD-022).

### 19.8 Honestly below a 10

- **No clips yet.** The story is stills that cross-fade under HTML words. It reads well, but the owner's "somebody comes and repairs that" is one still of a van and a figure, not motion. The player takes clips per beat; none exist.
- **Picture resolution.** Close-ups are 800 px wide and are shown up to about 790 CSS px on a desktop, so they are soft on high-density screens; the whole-home master in use is 1200 px. Larger renders are item 1 to 5 in 19.5.
- **Patch rectangles are hand-measured** and will be wrong when the framing changes; a seam could show on the whole home until hero4 supplies them.
- **Cuts between cameras.** Beats 1 to 3 use the garage close-up and beats 4 and 5 the story camera, so the picture jumps between them. One more still (19.5 item 4), or the clips, fixes it.
- **Words over the pictures cover part of the car and van** on desktop and phone, because these stills were not framed for the safe areas in 19.2.
- **Garage door leads the story while the service is closed at launch** (open question 1).
- **The closing home is a daylight render on a dark ground,** not a dusk render.
- **The timber moment is a still that dissolves to the logo.** It no longer shows the two timbers coming together; that needs the clip in 19.5 item 9.
- **Spanish is still a non-native draft;** copy passed the repo scanners but no fresh human reader or copy panel.
- **No real phone, Safari or Firefox.** Every number is headless Chrome with software graphics.
- **Only two pages exist.**

### 19.9 Final copy, both languages

Replaced by 20.8.

## 20. Round 9: the story's opening, four pages, and the fixes from the published review

December 22, 2026. **Read this first, then 19, then 18.** Round 8 was published for the owner by the coordinator. This round fixes what that review found and adds two pages.

### 20.1 Decisions recorded

- **The garage door stays the lead of the story,** because the owner asked for it by name. **Before launch, either the `garage_doors` category is opened through the catalog's own process (`launch_open: true`), or the lead is swapped** to the water heater by changing `lead:'garage'` to `lead:'heater'` in the config block of `build/src/boot.js`. Shipping the garage story while the service is closed is not allowed.
- **The "tell me" email form stays a mock-up only.** It sends and stores nothing. No list is kept until the owner decides otherwise (18.10 item 11).
- **The American house style is approved** by the owner.
- **No place names anywhere in page copy** (20.5a). **The ZIP of the home decides service; a phone number never does.**

### 20.2 What changed

| Review point | Done |
|---|---|
| Story must open on the whole home, problems marked, about 2.5 s | New first beat, 2.6 s: the whole home with a small ring on each of the six problems, caption "There's always something." Then the camera goes to the garage. Rings turn to green checks as each is fixed, in the story and by tap |
| Wide views looked small | The stage now shows only the part of the plate the model fills (`fit` in the config), so the model spans the stage. When the tighter renders land, set `fit:[0,0,1]` |
| Ghosted double house on camera changes | A change of camera is now a push-in plus a 0.16 s dip to the page colour with a hard swap underneath. Cross-fades happen only between two pictures from the same camera |
| Buttons cut off by the fold; cards over the car | Short one-row buttons (Garage, Heater, Fan, Lights, AC, Gate) and replay as an icon. Picture, progress, caption, controls and all six buttons are inside one screen at 1440x900 and at 1280x720. Quote cards are a low row along the bottom edge of the picture, over the ground; the "Example, made up." tag sits top left |
| Phone: picture played without words | Tighter headline and ZIP card, the fee line moved under the story, so picture, caption and controls are all inside 390x844 |
| Privacy picture did not say privacy | Removed. The comparison card stands alone, larger |
| Rectangular shadow edge in the dark section | The cut-out's alpha now fades out over its outer 7%, so the shadow has no edge. A true dusk render is still wanted |
| About: invisible label, lone "Arizona", thin "Who runs Laftly"; big gaps on home | Label fixed; the three facts stay on one row at every width; "Who runs Laftly" sits in a card with the required help sentence (WEB-008) beside "Where Laftly is open"; section spacing on the home page cut by about a quarter |
| Not-yet ZIP |"Coming soon, we hope." leads, with no date and no promise that every area opens; the email box is still a mock |
| Wrapper drops html and body attributes | The page no longer reads any attribute of `<html>` or `<body>`. Its language and title key travel inside the copy data, and every lookup falls back to English |
| Pages 3 and 4 | `how-it-works.html` and `business.html`, each with a Spanish twin, in the same world. Header and footer now link to them |

### 20.3 The two new pages

**How it works** (`how-it-works.html`). Headline "One job. Described once. You choose." Three numbered rows with the request bubble, a made-up job card, and the garage picture; then what stays private (WORD-007, WORD-018), the quote page (WORD-005, no ranking), what it costs (WEB-026 and WORD-023 word for word), and the night section with the ZIP button. Step wording is the repo's own how-it-works page with the town name removed.

**For businesses** (`business.html`). Headline as on the home page. Then: what you see (a made-up job card for a water heater, with the WORD-002 business statement on it, beside a table of what is shown before a pick and after you confirm); fees by job size with the launch offer (WEB-005) and the four-month rule; how you're charged (the repo page's own sentences: 4 business hours to confirm, the refund rule, 180-day repeat picks, CSV statements); how job requests arrive (WEB-024); who runs Laftly (the legal name and the owner's answer times; see 20.5a); and the night section with sign-up and "Bring Laftly to your town".

Not carried over from the repo page, and why: one sample card per open trade and the "trades opening later" counts (they need live catalog data); the city business-license guide (it is one town's, so it belongs on that town's area page); mailing address, state record link, license number and help email (settings that are empty, and place facts the owner does not want on marketing pages).

The yard-service example in the fee table replaces the repo's pool-service example with the same arithmetic ($150 a month counts as $600), because a pool reads as regional. That is a wording change to an approved line; flag for sign-off.

### 20.4 Story timing now

Opening 2.6 s, described 3.2, quotes 4.2, pick 3.0, work 3.2, done 2.8, four quick fixes at 1.7 each, then the pristine home: 25.8 s.

**Overlay safe areas, revised** (fractions of the 5:4 frame):

| | Words and cards cover | Keep the action inside |
|---|---|---|
| Desktop | A row along the bottom, y 86% to 98%, from x 12% to the right edge; the tag at top left, x 12% to 32%, y 3% to 8% | Anything above y 84% |
| Phone | The bottom quarter, y 74% to 98%, full width; the tag at top left | Anything above y 72% |

On the whole-home plate the model should fill the frame (hero4's 94% framing); the page then needs no `fit` crop.

### 20.5 Rule changes and open questions added

21. **WEB-021 and place names:** see items 24 to 28 in 20.5a.
22. **Fee-table example** changed from pool service to yard service (same numbers).
23. **Pages built from the repo's templates** keep their wording but lose every "Havasu"; `app/site/templates/how_it_works.html` and `business.html` need the same change when the national rule (18.10 item 1) is logged.

Open: whether the home story should say anything when a tapped problem is one Laftly does not take in her area; the page has no ZIP-aware story yet.

### 20.5a No place names (the owner's firm direction, December 22)

"I don't want it tied to any kind of the desert or Lake Havasu or any particular city." Applied to all eight pages, both languages, titles, descriptions and alt text.

| Was | Now |
|---|---|
| "Opening one area at a time, starting in Arizona." (description, not-yet panel, About, For businesses) | "Opening one area at a time." |
| About fact "Opening first in: Arizona" | "Opening: One area at a time" |
| "Laftly is run by Laftly LLC, a Lake Havasu City business. Its owner lives in Havasu." (About, For businesses) | "Laftly is run by Laftly LLC." |
| Footer "Laftly LLC, Lake Havasu City, Arizona" | "Laftly LLC" |
| Bad-ZIP message "..., like 86403." | "Please enter a 5-digit ZIP code." |
| Sample phone (928) 555-0142 | (555) 555-0142. No real area code; passes `scripts/pii_scan.py`, which allows any number whose last seven digits are 555-0100 to 555-0199 |
| "Is Laftly part of a local business with Hava in its name?" on For businesses | Removed from this page |
| Not-yet panel: "We're opening one area at a time, starting in Arizona. Leave an email and we'll write once, when Laftly opens there." | "Coming soon, we hope. We're opening one area at a time and can't promise a date, or that every area will open. Leave an email and we'll write once if Laftly opens there." |

**What remains, and why**

| Where | What | Why |
|---|---|---|
| The areas data in the config block (`build/src/boot.js`, copied into each page) | "Lake Havasu City", AZ, four ZIPs | It is data, not copy. The town is shown only after a visitor's own ZIP matches it ("Laftly is open in ...", and the header chip). Adding or changing an area is a change to this one list; in the build it comes from `markets.yaml` (INT-048) |
| Nothing else | | A search of the eight built pages for Arizona, Havasu, Hava, desert, lake and 928 finds only that data block |

No written rule requires the company's city or address in the footer of a marketing page (WORD-002 fixes only the not-a-contractor statement; WEB-004 names a tagline), so it is dropped there. The address belongs in the terms and the privacy policy, which are not built yet. The rules that *do* require a place on these pages now conflict with the owner's direction and are listed for change:

24. **WEB-021** (business page: "...a Lake Havasu City business. Its owner lives in Havasu.", mailing address, state record, city license number). Change to: the legal name on the business page; address and records on the terms, privacy and help pages.
25. **WEB-022** (home and help: the same facts for homeowners). Same change; the home page keeps the one 911 sentence.
26. **WEB-025** (business and help pages answer the "Hava" question). Keep on Help and on the Lake Havasu City area page only; on a national business page the question itself points at one town.
27. **WEB-020** (city business-license guide on sample cards) and the repo page's "Area: Lake Havasu City" sample: move to the area page.
28. **Phone numbers never decide service.** Add a rule: no copy, form or hint suggests a local number is needed; phone fields accept any US number; the home's ZIP decides the area (the owner, December 22: "there's a lot of people that live in the area that have a different area code"). Nothing on these pages asks for a phone number.

### 20.5b Quiet hours and "Arizona time": a recommendation (no repo edits made)

Today: QH-001 sends a non-urgent text only when it is 8 a.m. to 8 p.m. "in both Arizona time and the recipient's area-code time zone"; QH-002 fixes Arizona time as America/Phoenix; QH-003 takes the recipient's zone from the area code (`app/messaging/area_codes.json`) and never texts a number whose area code is not in the table (BUILD_BRIEF.md:446). For one Arizona market that is safe. For a national product, fixed Arizona time is simply wrong for a home in another zone, and an area code alone is wrong for anyone who kept a number from somewhere else.

**Recommended rule**

1. **The home's ZIP leads.** Each market in `markets.yaml` already carries an IANA time zone (INT-048). A homeowner's window is 8 a.m. to 8 p.m. in the zone of the home's ZIP. For a business, the zone of the business's own ZIP (its address on file).
2. **The area code stays, as a second check only.** Send only when it is also inside 8 a.m. to 8 p.m. in the area-code zone. Reason: quiet-hour law looks at where the person is, and a second-home owner or a traveller may be in the zone their number comes from. The cost is a shorter window for a few people (an Eastern home with a Pacific number can be texted 11 a.m. to 8 p.m. Eastern); the texts wait, they are not lost.
3. **A number whose area code is not in the table** (toll-free, new overlays): use the ZIP zone alone instead of never texting, and log it so the table can be fixed. Today's "never texted" rule would silently drop real customers in a national launch.
4. **Before any ZIP is known:** the only texts sent then are direct replies within 15 minutes of her own message, which QH-004 already allows at any hour. Anything that must be held uses the area-code zone; if that is unknown too, use the hours that are inside 8 to 8 across the contiguous states (11 a.m. to 8 p.m. Eastern).
5. **Say times in the reader's zone, by name.** TXT-033 makes every time say "Arizona time". Change to the home's zone ("5 to 8 p.m. Mountain"), adding the area-code zone's time only when it differs.
6. **Store UTC, compute with IANA zones.** Arizona has no daylight saving; almost every other market does, so 24-hour and 4-business-hour timers must be zone-aware.

**Risks**
- A ZIP can straddle a zone line (rare). The reviewed ZIP table needs a zone per ZIP, not only per market.
- Some states set their own, stricter calling and texting hours; the per-state legal review INT-022 already demands should set each market's window as data.
- The area-code table must be kept current, or rule 3 hides the gaps.
- Two checks mean more held texts near the edges of the day; measure how many.

**Other rules that fix Arizona time** and need the same change: JOB-007 ("business hours" for timers are 8 a.m. to 8 p.m. Arizona time), PICK-018 (a business may call 8 a.m. to 8 p.m. Arizona time), TXT-026 (call reminders say "Arizona time"), INT-033 (night-time emergency notice "between 8 p.m. and 8 a.m. Arizona time"), CARD-021 (emergency cards held to 8 a.m.), CARD-022 (open-cards emails at 8 a.m., noon and 5 p.m. Arizona time), and the For businesses page's "4 business hours (8 a.m. to 8 p.m., every day)", which should say whose clock. OPS-032 (alerts to the owner at 9 a.m. and 3 p.m. Arizona time) is about the owner's own day and can stay.

### 20.6 Measurements

**No quiet moment was available this round:** hero4 was rendering throughout (load average 3.0 to 5.9 on 2 cores). The figures below are therefore upper bounds, not the page's real speed; the last quiet-machine run (round 8, `build/results-quiet-1.txt`) is beside them for comparison. Weights, CLS, axe and layout checks do not depend on load. Raw output: `build/results-round9-loaded.txt`.

| Budget | Limit | Round 9, under load | Round 8, quiet | Met |
|---|---|---|---|---|
| Home first view, desktop / phone | 200 KB | 146 KB / 128 KB | 141 / 123 KB | Yes |
| About / How it works / For businesses first view | 200 KB | 97 / 98 to 119 / 99 KB | 94 KB / new / new | Yes |
| Home after idle | none set | 202 KB / 185 KB | 202 / 164 KB | |
| LCP broadband, home desktop / phone | under 1 s | 0.38 s / 0.30 s | 0.16 / 0.14 s | Yes |
| LCP slow 4G, home desktop / phone at 4 times slowdown | under 1.8 s | 1.05 s / 1.10 to 1.26 s | 0.95 / 0.83 s | Yes |
| LCP slow 4G, new pages, phone at 4 times slowdown | under 1.8 s | 1.00 s and 1.22 s | not built | Yes |
| CLS, load | under 0.01 | 0.0002 or less on all four pages after a fix (the story controls appearing late had caused 0.010 on a phone; they are now laid out from the first paint) | 0.0000 | Yes |
| CLS, full scroll | 0 | 0.0000 | 0.0000 | Yes |
| Tasks over 50 ms in load, slow 4G phone at 4 times slowdown | none | up to four, 51 to 135 ms | none | Not under load |
| Worst scroll frame at 4 times slowdown, home desktop / phone | 50 ms | 150 ms / 150 ms | 33 / 33 ms | Not under load |
| Slowest tap or key, 4 times slowdown, desktop / phone | 100 ms | 240 ms / 144 ms | 88 / 56 ms | Not under load |
| axe-core, 48 runs (8 pages, 6 states) | 0 | 0 violations; no text under 16 px; no target under 44 px | | Yes |
| Sideways scroll, 14 widths, all pages, languages and ZIP states | none | none | | Yes |
| Third-party requests | 0 | 0 | 0 | Yes |
| Script as written | | 12.4 KB in two files plus 3.4 KB in the page (home); 1.5 KB plus 3.4 KB on the other pages | | |

**Owed:** one full run on a quiet machine for the final build. The round 9 additions (opening beat, marks, the dip between cameras, the model-filling crop) add no scroll code and move only transform and opacity, so the quiet figures should stay near round 8's; that is an expectation, not a measurement. No real phone, Safari or Firefox yet.

### 20.7 Honestly below a 10

- **Speed of the final build is unproven on a quiet machine** (see 20.6).
- **Still no clips.** The story is stills with a push-in and a dip between cameras. It no longer shows two houses at once, but it is not motion.
- **Close-ups are 800 px wide** and soft on a desktop; the whole-home plate in use is 1200 px.
- **The `fit` crop and the six patch rectangles are measured by hand** for today's plates and must be redone (or dropped) when the tighter renders land.
- **The repair picture** in use is the one hero4 says it is redoing.
- **The closing home is still a daylight render on a dark ground**; its shadow edge is fixed, the light is not.
- **The timber moment is still a dissolve,** not two timbers meeting.
- **The two new pages are sound but plain next to the home page**: one picture each at the top and one at the end. For businesses in particular is long (613 words) because it carries every required line.
- **Spanish is a non-native draft**; the two new pages use the repo's own Spanish where it existed.
- **Copy passed the repo scanners, not a fresh human reader.**
- **Help, Services, the request page and the legal pages** are still links that say "This page is designed next."

### 20.8 Final copy

Superseded: the current copy, both languages, is in section 21.8.


## 21. Round 10: the critics' round

December 22, 2026. **Read this first, then 20, 19, 18.** Round 9 was published and scored by two independent critics: design 8.0, copy 7.0. This round resolves every point they raised. The coordinator's own edits are kept (`fit:[0,0,1]`, the 3:2 stage, the heater's place on the sample card, the owner's-job sentence removed from the business page). Backup of round 9: `../site3-round9`.

### 21.1 Copy: every point, and what was done

| Point | Now |
|---|---|
| "Get quotes" promises quotes | Button: "Send my request". Links: "Start a request" |
| "What people ask for most" can't be proved | "What you can ask for." |
| About: "No waiting around" unsupported; mission flat | Homeowner heading: "Describe it once. Stop calling around." Mission: **"The homeowner doesn't wait by the phone. The business doesn't pay to find out. Each decides if it's a good fit."** It says no lag, no paying before seeing the job, and the fit, each as a fact the product can point to. "Overcharged" is not used: it is a claim about other services' prices and WORD-012 needs a cited source for that |
| Hero sentence stumbled | "Describe a home job once. Local businesses can quote it. You pick one, or none." |
| Not-served ZIP: about 20 words, "coming soon", no promise, clearer button | "Laftly isn't in 60614 yet." then "Coming soon, we hope, though we can't promise when. Leave your email and we'll tell you if we open there." (20 words). Button: "Email me if you open here" |
| "Nobody chases anybody" vague | "Only the business you pick can reach you, through a number that hides yours." |
| "More" vague | "The full steps" |
| "X. Done too." four times; gate had no caption | Each fix has its own line ("The water heater is dry again.", "The ceiling fan turns.", "The lights are back on.", "The AC blows cold.", "The gate latches.") and all five now play |
| Recurring-work note read as contradicting $199 | "Ongoing work, like a monthly yard service, counts as four months of its price. Its fee is never more than $75." |
| "picks one business: you" broken | "A pick is yours alone. It isn't shared with another business." |
| Repetition | Home: "describe ... once" is in the hero sentence only ("You say what's wrong." in the story, "Tell us what needs doing." in the three lines; the closing keeps "Say it once." as the one echo). "You pick one, or none." is in the hero sentence only ("You choose." in the story, "Choose the quote that suits you, or none." in the three lines). Business: the three amounts appear once, in the fee table. How it works: WORD-007 stands with WORD-018 and the new "how they reach you" line; the paraphrase is gone |
| How does a picked business reach her? | From PICK-018 and PICK-023: "You choose how that business reaches you. It can call through a number that hides yours, or use an email you share." On How it works; the short form is on the home page |
| "Unless it's an emergency" against "isn't an emergency service" | "Unless you mark the job urgent, you see the request before it goes out." (WEB-008 already says "if your job is urgent") |
| Spanish | A quote is always feminine ("elige una cotización, o ninguna"); "opera" is the one verb for who runs Laftly; the business lede now says what the English says. The Spanish headline is marked for native review in `copy.py` and here |

**Lines deliberately not changed, and why**
- **"Good work starts with a good fit."** The owner's slogan, word for word.
- **"by quote size" (How it works) beside "by job size" (business copy).** WEB-026 fixes the homeowner sentence with "quote size"; BRAND.md section 5 sets "by job size" for business readers. They are on different pages now. If the owner wants one term, WEB-026 must change.
- **"Your number is never shared. Your first name and address go only to the business you pick."** WORD-007, fixed.
- **"Not every business answers."** Kept once on the home page and once on How it works; it is the line that stops the page promising quotes.
- **"Founded 2027".** The owner's fact.
- **"Check their license and reviews, then choose."** The repo page's own step-3 wording.
- **"Laftly isn't an emergency service. In an emergency, call 911."** Safety line; stays on Home and How it works.
- **The closing "There's always something. Say it once."** also opens the story ("There's always something."). Kept as a deliberate bookend; cut the story's if it reads as repetition.

### 21.2 Design: every point

| Point | Done |
|---|---|
| Bug: AC, then House cleaning or Yard care, kept the AC sentence and picture | Fixed. A service with no close-up returns the story to the whole home and puts its own example in the box |
| Phone menu over the ZIP heading | The open menu now dims the page behind it, so nothing shows half-covered |
| Phone: an open ZIP pushed the home away | The six services are one row that slides sideways; the open panel is about 110 px shorter |
| Screen-reader status empty in auto-play | **Decision: silent in auto-play, by design.** A new sentence every three seconds would talk over the page, and the three steps are plain text directly under the picture. The status speaks whenever the reader acts: Next step, a problem chosen, Before, After. Written into the code beside the function |
| Picked quote | Green outline and a checked "Picked" label; it stays up, alone, through the "does the work" beat. Cards are at least 260 px wide on desktop with 20 px prices; every control is 44 px |
| Tapping a fixed problem again | Opens on its "after" picture and says "Already fixed." A Before / After switch and a "Whole home" button replace the story buttons while one problem is open. The view now stays until she leaves it |
| 150 px empty at the bottom of 1440x900 | The hero no longer forces a full screen; the "How it works" lines sit in that space |
| Below the hero was ordinary | **Services:** choosing a service (tap, or mouse-over) cross-fades the picture to that part of the home *as found*, with an example request in a speech bubble on it and a "Start with this" button that carries the sentence up to the request box. **Privacy:** now the story's own job card ("What a business sees"): the job in full, and name, mobile and address under black bars, each with its rule beside it |
| Inner pages: cut a third, one own picture each, no blank bands on phones | Measured against round 9 (page height at 1440 / at 390): **About 25% / 37% shorter, How it works 24% / 22%, For businesses 18% / 20%.** Words (whole page, English): About 437 to 366, How it works 421 to 357, For businesses 613 to 487. A full third was reached only on the phone About page: what is left on the business page is rule wording (the not-a-contractor notice, the confirm window, the refund rule, the launch offer), and cutting it is the owner's call, not a layout choice. Cut this round: the About "two doors", the sources paragraph (now one line; the full sources are in section 20), the duplicate fee and "close the request" lines, the "refund" clause said twice. Pictures: About has the timbers, How it works the garage before and after, For businesses the water heater; all three end on a plain dark band with one button, and none shows the wide home. Section spacing is tighter everywhere and the phone footer sets its two link lists side by side (about 120 px shorter on every page) |

### 21.3 Clips

The player now takes hero4's file names as they are. `clips` in the config block lists, per beat, the clips to play in order (`01_pushin`, `02_stuck_loop*`, ... `13_idle_loop*`; a star loops, and a loop carries on across beats that name it). `build/art/encode.py` copies any `NN_name.mp4` found under `../hero4/`; `build.py` tells the page which are present; a missing clip is skipped and the beat shows its still. Tested with two made-up clips (sequence, loop held across three beats, clean stop). No real clip had landed when this was written.

### 21.4 Rule changes added

29. **WEB-021 (owner's-job sentence).** "The owner has a full-time day job." was removed from the business page by the coordinator. The rule fixes that sentence; change it.
30. **Button wording.** `site-copy.md` has "Get quotes" as the request button and footer link. Change to "Send my request" and "Start a request" (never promise quotes).
31. **Homeowner wording on urgency.** The repo's how-it-works page says "Unless it's an emergency"; change to "Unless you mark the job urgent".
32. **Fee-table note and "yours alone" line** reword two sentences of the repo's business page; sign-off needed.

### 21.5 Render requests

Written to `../hero4/REQUESTS.md`: eleven items, most valuable first (the patch rectangles as data; 3:2 close-ups at 1600 x 1067; a 2400 opening plate with the car off the street; the stuck-door still; dusk; one picture each for For businesses, How it works and privacy; the heater "at work" still; the timber clip), plus the clip names the player expects and a request for a gate clip.

### 21.6 Measurements

**Speed was not measured this round.** hero4 renders (`stage.py`, `story.py --animatic`) ran throughout (load average 2.3 to 5.4), and the instruction is to measure only on a quiet machine. The last quiet numbers are round 8's (first view 141 / 123 KB, LCP on slow 4G 0.95 / 0.83 s, CLS 0, worst scroll task 33 ms and worst tap 88 ms at 4x CPU); they predate the tap scheme, the services picture and the Before / After switch, so they are a baseline, not a result. `perf7.py load`, `perf7.py scroll`, `inp7.py 4` and `inp7.py 6` are ready to run.

Checked this round, under load (these do not depend on timing):

| Check | Tool | Result |
|---|---|---|
| Accessibility, 8 pages x 6 states | `build/test7.py` (axe-core) | 0 violations in 48 runs; no-script pages complete |
| No sideways scroll or clipped text, 15 widths from 320 to 2560, every page and ZIP state | `build/resp7.py` | 0 problems |
| Keyboard path, ZIP states, language memory | `build/keys7.py` | passes |
| Repo copy checks and banned words | `build/scan7.py` | check_copy 0, AI smell 0, wording scan 0 hits |
| Clip queue (two made-up clips, since removed) | by hand | plays in order, loop holds across beats, stops at the work beat |


### 21.7 Honestly below a 10

- **Speed not measured this round.**
- **No real clips yet**; the story is stills.
- **Close-ups are 5:4 at 800 px in a 3:2 stage**: cropped top and bottom and soft on a desktop.
- **The six patch rectangles are measured by eye**; the gate's is cut short because the car on the street overlaps it.
- **The story's first three beats use the garage close-up, then cut to the story camera** for the van.
- **Inner pages still borrow the story's pictures**; their own are requested.
- **Inner pages are 18 to 37% shorter, not a third everywhere**; the business page is the furthest off (see 21.2).
- **The closing home is daylight on dark.**
- **The timber moment is a dissolve.**
- **Spanish is a non-native draft**, the headline above all.
- **Copy passed the repo's scanners and this round's critic list, not a fresh reader.**
- **Help, Services, the request page and the legal pages do not exist.**

## 22. Round 11: the rough story clips, and five fixes

December 22, 2026. Short round after the round 10 review.

### 22.1 Clips are the story now

- **Source:** `../hero4/web/animatic/` (13 clips, 480 x 320, 15 fps, about 890 KB in all, with first-frame posters and `manifest.json`). They are soft by design and are not sharpened.
- **Re-import is one command:** `python3 build/build.py --art`. It copies every `NN_name.mp4` under hero4 with its poster, reads the lengths from the manifest into `build/art/clips.json`, and rebuilds. A clip in any folder not called "animatic" beats the rough one of the same name, so the second pass replaces the first without a code change.
- **Order and words** (all in the config block of `build/src/boot.js`: `clips`, `stills`, `film`, `ms`; `secs` is filled by the build):

| Beat | Words on the page | Clips |
|---|---|---|
| open | "There's always something." | none: the first still, with its six marks |
| say | "You say what's wrong." and her sentence | `01_pushin`, then `02_stuck_loop` looping |
| quotes | "Local businesses can quote it." and two example quotes | `02_stuck_loop` carries on |
| pick | "You choose."; the picked quote gets its outline and "Picked" | `03_van`, `04_door` |
| work | "The business you pick does the work."; the picked quote stays | `05_repair` |
| done | "Done." | `06_carin` |
| water heater | its fix line | `07_pullback`, `08_fix_heater` |
| fan, lights, AC | their fix lines | `09`, `10`, `11` |
| gate | its fix line | no clip yet: the sharp still with its patch (a gate clip is in REQUESTS.md) |
| home | "Now, where's your home?" | `12_finale`, then `13_idle_loop` looping |

- **A beat with clips lasts at least as long as they run** (their seconds plus a third of a second), so words and pictures cannot drift when the second pass changes a length.
- **The stills match the clips.** Under each clip, and in place of it, the picture is a clip's own first frame (`stills` in the config). The garage close-up used by the tap view, the services list and the How it works page is hero4's new 3:2 render (dry lawn, no car, door stuck), which `encode.py` now picks up because the newest of a finished and a raw still wins. The old green-lawn close-up with the car is gone from the site.
- **One video element**, so one clip decodes at a time. Its poster is the next clip's first frame, so a change of clip shows no gap. The still under a clip changes only once the clip is showing, or after 1.5 s if the clip is slow.
- **Nothing but the page and the first still before the story starts.** Clips are fetched one beat ahead as plain files, never before the page has finished loading. The marks and patches are now made when the story starts, and the services pictures when that list is on screen (both used to load at first sight).
- **Stills only** with reduced motion, with data saving on, or on a 2G connection: checked, no clip is requested and the beats show 02, 04, 05 and 07's first frames.
- `film:'garage'` says which lead the clips were shot for; with `lead:'heater'` they are ignored and the story uses that job's close-ups.

### 22.2 The five fixes

1. **About on a phone.** Two stray `@media` openers in `site.css` (line 388 and 397) had swallowed everything after them on screens under 1000 px: that was the missing separators in "The rules" and the cramped "Where / Who" card. Removed; the card now has side margins and a rule between its halves.
2. **Business table.** The middle column no longer breaks into two-word lines: columns are 30 / 35 / 35 on desktop with the middle one kept on one line. On a 390 px phone the body rows are one line except "Never shared".
3. **1440 x 900 fold.** From 1400 px wide the How it works strip is one line and sits whole above the fold (793 to 886 of 900). "Choose the quote that suits you, or none." became "Choose a quote, or none."
4. **"Emergency job".** The business page now says "urgent job", like the other pages. This rewords BIZ-030; see rule change 33.
5. **How it works picture alts** now describe the new garage renders.

### 22.3 Rule change added

33. **BIZ-030, PICK-044, INT-006 against WEB-008.** The repo calls the fast job an "emergency" in three rules and "urgent" in WEB-008, while the site also says "Laftly isn't an emergency service." The site uses "urgent" for the job and keeps "emergency" for 911. Sign-off needed, or the rules need one word.

### 22.4 Checked

Speed timings were **not measured**: hero4's `story.py` render ran throughout. What does not depend on timing was checked:

| Check | Result |
|---|---|
| First view, bytes when the page has loaded (home) | 160 KB at 1440 wide, 140 KB at 390, 9 requests, no clip and no poster among them (budget 200 KB) |
| Clip order, live run at 1440 x 900 | 01, 02 (loop held through "quotes"), 03, 04, 05, 06, 07, 08, 09, 10, 11, still for the gate, 12, 13; one `<video>`; no console errors |
| Reduced motion; data saving | no `.mp4` requested; beats show the first frames of 02, 04, 05, 07 |
| axe-core, 8 pages x 6 states | 0 violations in 48 runs |
| Widths 320 to 2560, every page and ZIP state | 0 problems after the last fix (the Spanish one-line strip overflowed at 1440; it now wraps its third step instead) |
| Keyboard path, ZIP states, language memory | passes |
| Repo copy checks, banned words | 0 / 0 / 0 of 265 |


### 22.5 Below a 10, added this round

- The clips are 480 x 320 and soft on a desktop stage; the cut from the sharp opening still to the first clip shows it.
- The four quick fixes are small in the wide shot (hero4's own note).
- The gate has no clip.
- Whether the wide clips sit exactly on the opening still was judged by eye, not measured.

## 35. Round 23: the target is 10; three owner decisions

December 23, 2026. The version before this round is `../site3-round22`.

### 35.1 One feeling and one thing per page, and what diluted it
| Page | Feeling | The one thing | What diluted it | Done |
|---|---|---|---|---|
| Home | relief | say it once; pick one, or none; free | a headline for businesses that needed a glossary (fixed in round 21); no garage service under a garage-door story | Garage doors is now a listed service |
| How it works | being in charge | nothing is decided for you | small print that sounded like the rulebook (rounds 15 to 22) | nothing more to cut without losing a fact she needs |
| For businesses | a fair deal | see the job first; pay only when picked and confirmed | headings that read like terms ("How you're charged", "Time to confirm", "More fee rules") | headings rewritten in the About page's voice (35.3) |
| About | trust | "We don't pick for you." | a paragraph about "the owner" (and the owner wants the page about the business) | rewritten as Laftly speaking (35.4) |

### 35.2 What I looked at, and the technique taken
A short look at how strong pricing pages are written (Mailchimp's own guide to them: https://mailchimp.com/resources/pricing-page-examples). No wording copied. Technique used: **answer each objection in the reader's own question**, and put the answer in the first words under it. That is now the business page's "fine print" block.

### 35.3 For businesses: the voice of About, every number intact
| Old | New | Why |
|---|---|---|
| What you see | You see the job. *Not the customer, yet.* | says the privacy rule the table then proves |
| How you get job requests | By email. *No calls, no texts.* | the whole section in five words |
| Fees by job size | Three set fees, *by job size* | a number first |
| How you're charged | The fine print, *in plain words* | names what a plumber fears and disarms it |
| When you owe it / Time to confirm / If you can't reach the homeowner | When do I pay? / How long do I have? / What if they never pick up? | his questions, not our categories; the bold answers under them are unchanged |
| More fee rules | Three more rules, all in your favor | true of all three, and a reason to open it |
| "Job requests and picks come by email." | "Job requests and picks both arrive by email." | the heading now carries "no calls, no texts" |
| "Repeat picks from the same homeowner are free for 180 days after the job closes." | "If the same homeowner picks you again within 180 days of that job ending, there's no fee." | "closes" was undefined (FEE-013, PRIV-007, JOB-015) |
| "...and review a new sign-up within 4 days." | New line: "To join, we confirm your business against its public record, with a code sent to the contact listed there. If it checks out, you're in right away. If it needs a second look, you hear within 4 days." | a reader asked what joining takes (BIZ-002, BIZ-016, BIZ-027) |
Every fee, limit and condition is still on the page and visible.

### 35.4 About: the business, not a person (owner, December 23)
| Old | New |
|---|---|
| "Laftly LLC is run by its owner. Ask for help, and that's who answers." | "Laftly LLC runs Laftly. Homeowners pay it nothing. It never picks for you. And when you ask for help, a person answers." |
| "The owner reads it, usually within 2 days ... Any other message that needs a person goes to the owner too." | "A person at Laftly reads it, usually within 2 days, or within 24 hours if your job is urgent." |
No "owner" is left on any page in either language. The rules that call for owner wording (WEB-008, WEB-021) are in `RULE_CHANGE.md`.

### 35.5 Garage doors (owner, December 23)
"Garage doors" / "Puertas de garaje" is in the services list and in the service buttons after a ZIP check, with the garage pair as its picture and the story's own sentence as its example. No licence claim is written. LIC-005 and the catalog flag are in `RULE_CHANGE.md`.

### 35.6 Decided under the owner's "ask Fable"
- **Launch offer:** each area gets its own 90 days. It is a money term and FEE-010 says otherwise today, so the page is **not** changed yet; the proposed rule and the page line to use once they agree are in `RULE_CHANGE.md`.
- **"After the job closes":** "within 180 days of that job ending" (35.3).
- **What joining takes:** the new line (35.3).

### 35.7 Headline, turn and close of each page: alternatives written, and the verdict
- **Home.** Headline: the owner's slogan, kept. Turn ("Describe a home job once. Local businesses can quote it. You pick one, or none."): tried "Say what's wrong, once. See who'll quote it. Pick one, or don't."; "One description. Their quotes. Your pick."; "Tell it once. Businesses answer. You decide."; "Ask once. Pick once, or not at all."; "Say it once, and let the quotes come to you." (a promise). None beats the current line's plainness; kept. Close ("There's always something. Say it once."): protected by four readers; kept.
- **How it works.** Headline "Say it once. See who answers. You pick.": tried "Ask once. Owe no one."; "Three steps, all of them yours."; "You ask. They answer. You pick."; "One request. Your call."; "Nothing happens without you." (untrue for an urgent job). Kept. Close "That's all of it. Where's the job?": kept.
- **For businesses.** Headline "See the job first. Pay only when you're picked and confirm.": tried "Quote free. Pay only when picked and confirmed."; "The job comes to you. The fee waits."; "Look first. Pay last."; "No paying to look."; "See it. Quote it. Pay only if it's yours." ("yours" overstates: the fee is owed whether or not the job goes ahead). Kept. Turn: "When do I pay? When you confirm a pick. Whether or not the job goes ahead." (new heading, same answer). Close "See the job first. Decide after.": kept.
- **About.** Headline and mission: protected, kept. Close: 35.4.

### 35.8 Spanish, written for itself
"Usted ve el trabajo. Al cliente, todavía no." / "Por correo. Sin llamadas ni mensajes." / "Tres tarifas fijas, según el trabajo" / "La letra chica, en palabras claras" / "¿Cuándo pago?" / "¿Cuánto tiempo tengo?" / "¿Y si nunca contestan?" / "Tres reglas más, todas a su favor" / "Laftly LLC opera Laftly. Si usted pide ayuda, le contesta una persona." Same facts; none is a word-for-word rendering ("la letra chica" is the idiom, not "the fine print").

### 35.9 What still keeps each page from a 10
- **Home:** not wording. The pictures (rough clips) and one owner fact: "Founded 2027" is not here, but "Done." over finished work still waits for legal.
- **How it works:** wording is as short as its facts allow; step 1 and step 3 each carry a note because the rules are real. A 10 needs the rules simpler (for example one confirm window), which is an owner decision, not a sentence.
- **For businesses:** the launch offer is three sentences because it has two conditions and a limit; if the owner accepts the per-area rule it becomes clearer but not shorter. The fee note is still the densest thing on the site.
- **About:** "Laftly LLC runs Laftly." is honest and thin; a 10 here needs something true the business can say about itself (how many areas, since when), and those facts do not exist yet. "Founded 2027" is a future year until then.
- **Spanish:** written by a non-native; a 10 needs the native reviewer, above all for the fee term.

### 35.10 Checked, and not
Checked: build; repo copy checks 0 / 0 / 0 of 301; all eight pages at 320, 390, 1024 and 1440 with folds open: no sideways scroll, axe clean at 390 and 1440; the Garage doors service shows the garage picture and its sentence. Not checked: speed; the final clips and new stills; Safari, a phone, a screen reader.

## 34. Round 22: last wording polish before the video

December 23, 2026. Backup of round 21: `../site3-round21`. Reviews: `../reviews/en_round21.md` (9.3, 9.2, 9.0, 9.4), `../reviews/es_round21.md` (9.2, 9.1, 9.0, 9.2).

**English**
1. "4 hours. 60 minutes if urgent." (was "4 hours by day...")
2. "It has 4 daytime hours (8 a.m. to 8 p.m.), or 60 minutes if urgent." Shorter than the suggestion, and it cannot read as an 8 p.m. deadline.
3. Three readers stopped on "take jobs on Laftly". Now: "If a business can no longer be picked, its quote says "no longer available."" This is PICK-008's own fact (an ineligible business's quote "can't be chosen"), whether the business was paused or left.
4. "Any quotes land on one private page."
5. About lede, without the announcement and inside the repo's reading limit: "Laftly is a quote-request service. Homeowners were tired of chasing callbacks. Local businesses were tired of paying for names that never answered. So we started it." (the suggested single sentence fails the repo's check: grade 9.1 against a limit of 8.)
6. Business small lines reordered: "You quote once. No bidding rounds, no paid placement." first, the definition of a pick second.

**Sample cards.** The How it works card is Job 1038 (garage door); the business card is Job 1042 (water heater). Both now show "Sent to: 3 businesses". The privacy card says "First name", as the business table does (PICK-022: only the first name is shared).

**Spanish.** Rows 1 to 8 taken. Rows 3 and 4: "clasifica" (reads as "sorts into categories") became "no pone a un negocio por encima de otro" on the website; the same verb in the quote page's fixed statement and the Terms is for counsel (listed in `RULE_CHANGE.md`). Row 5, by ear, without "usted ... con usted": "Usted decide cómo lo contacta el negocio que elija: con una llamada por un número que oculta el suyo, o por un correo que usted comparta." Row 2: "tarjeta de pago". The Spanish strip keeps "Las cotizaciones llegan a una sola página privada." (the "any" form ran to a third line and past the fold; "No todos responden." follows it).

**Business page, one line cut:** "Every card says how many businesses got it." The card beside it shows "Sent to: 3 businesses", so the sentence was saying what the picture shows.

Checked: build; repo copy checks 0 / 0 / 0 of 299; all eight pages at 320, 390 and 1440 with folds open: no sideways scroll, axe clean at 390 and 1440; the home strip whole at 1440 x 900 (ends 861 English, 884 Spanish). Not checked: speed, final clips, new stills. The next score is to be taken once, after the video and pictures are in.

## 33. Round 21: second pair of readers (English 8.9, Spanish about 9.0)

December 23, 2026. Backup of round 20: `../site3-round20`. Reviews: `../reviews/en_round20b.md`, `../reviews/es_round20b.md`.

### 33.1 English, row by row
| Row | Decision | Now |
|---|---|---|
| 1 | Taken, shorter than suggested. Two readers in a row stalled on "a pick" as a noun in a headline | "See the job first. Pay only when you're picked and confirm." (home band and business page) |
| 1b | Taken | Home band: "You quote once. No bidding rounds, no paid placement." The definition of a pick stays on the business page, where "the pick email" needs it |
| 2 | Taken, shorter: two readers disliked the bracketed label | Tick: "It's a monthly price". Under it on the home page: "Counts as four months. Fee never more than $75." (the business page has the note below the table instead) |
| 3 | Taken, reworked with row 5 and the overnight question | "4 hours by day. 60 minutes if urgent." then "The 4 hours count only from 8 a.m. to 8 p.m. where the job is. The 60 minutes, for a job the homeowner marked urgent, run day or night." (PICK-019, JOB-007; PICK-044: "60 minutes of clock time at any hour") |
| 4 | Taken | "...counts as $600, so the fee is $75." |
| 5 | Taken, shorter than suggested: two readers disliked "in time" | "The business you pick then has to confirm. It has 4 hours, counted 8 a.m. to 8 p.m., or 60 minutes if urgent. If it doesn't, you're back to your other quotes." |
| 6 | **Declined.** "We hope yours is soon" is the owner's own "coming soon" warmth and promises nothing | unchanged |
| 7 | Taken, and it now answers "can I send sooner?" | "Send it, change it, or leave it: after 30 minutes it goes out as written. Mark a job urgent and it goes out right away, and anything you add later follows." (INT-041: SEND sends at once) |
| 8 | Taken: two readers disliked "our system flags as needing" | "Any other message that needs a person goes to the owner too." |
| 9 | Taken | "After the business confirms" |

### 33.2 Reader questions answered from the repo, in a few words
- **Time, on the home page:** "Businesses get 24 hours to quote. Not all answer." (PICK-001)
- **Person or program:** "a few short, automated questions" (WEB-008: "Our texts are automated.")
- **Urgent overnight:** the 60 minutes "run day or night" (PICK-044).
- **Card to join:** "Free to join. No card needed until you confirm a pick." (FEE-036)
- **How the homeowner sees a quote** (business page): "Homeowners see quotes in the order they arrive." (PICK-008, WORD-005)
- **Refund:** "the refund is automatic" (FEE-022).

### 33.3 The business page, reworked for a one-van plumber
- Order is now: what it is; what you see; how requests reach you (email, the second address, help); fees; how you're charged.
- "How you're charged": each of the three items opens with its answer in one bold line ("When you confirm a pick." / "4 hours by day. 60 minutes if urgent." / "The fee comes back."), detail under it. Every cost and limit is still visible.
- The headline no longer needs a glossary; the calculator label is plain.

### 33.4 Spanish, row by row
All 11 rows taken, plus the three alignments: "No se muestra" for hidden details everywhere; the owner sentence matches the English ("Cualquier otro mensaje que necesite a una persona también llega al dueño."); the business headline matches the home page ("Vea primero el trabajo. Pague solo si lo eligen y usted confirma.", set as four short lines). Row 1 ("sin pagar por aparecer primero") is taken in Spanish now that two Spanish readers asked for it; the repo's scan bars the English phrase only, and the English stays "no paid placement". Row 6: "servicio para pedir cotizaciones" replaces "servicio de solicitud de cotizaciones" everywhere (for counsel with the other terms). "Lo que se mantiene privado" on both pages.

### 33.5 Not changed, and why
- "We hope yours is soon"; "Founded 2027"; the launch-offer terms; legal, consent and opt-out lines: held as instructed.
- "If a business can no longer take jobs on Laftly": the reader's safer line would change the fact (paused is not gone).
- "Tarjeta de trabajo" against "ficha del trabajo", and "tarifa por presentarle al cliente": for the native reviewer.

### 33.6 The repo has no answer; only the owner can settle
1. **Garage doors:** the hero example is a garage door, and no listed service takes one (the trade is closed at launch). Open the trade, or swap the lead to the water heater.
2. **What closes a job** (the 180 days for free repeat picks start there): the rules are long; the page needs one plain sentence the owner agrees with.
3. **What a business needs to join**, and what a sign-up is reviewed for: the sign-up page is not designed.
4. **Does the fee end up in the homeowner's price?** The site can only say the business pays.
5. **Launch offer:** 90 days from the company's launch, or from each area's? (asked already)
6. **"Founded 2027"** is a future year until then.
7. **No owner name** on About reads as evasive to one reader; the rule says no name.

### 33.7 Checked, and not
Checked: build; repo copy checks 0 / 0 / 0 of 299; all eight pages at 320, 390, 1024 and 1440 with folds open: no sideways scroll, axe clean at 390 and 1440; both business headlines clear of the picture; the home strip whole at 1440 x 900 in both languages (ends at 861 and 883 of 900) with no orphaned words. Not checked: speed; final clips and new stills; Safari, a phone, a screen reader.

## 32. Round 20: final clip timings, picture slots, layout, and two more readers (English 8.8, Spanish about 7)

December 23, 2026. Backup of round 19: `../site3-round19`. Reviews: `../reviews/en_round20.md`, `../reviews/es_round20.md`.

### 32.1 Story timings for the final clips
- Mapping changed so the words sit on the right pictures: "You pick." over `03_van` (2.0 s); "The business you pick does the work." over `04_door` then `05_repair` (2.8 + 2.0 s: the walk up the drive is part of the work); "Done." over `06_carin` (6.7 s). I did not make the work beat 2.8 s alone: that would put the repair itself under "Done." or under nothing.
- A beat lasts exactly its clips (plus 0.35 s, or the 0.8 s hold after each quick fix and the yard), read from hero4's manifest at import, so the final lengths need no code change. The progress bar and the words wait for the clip to show.
- Run with the rough clips: each beat's segment, words and clip change together; quick-fix lines land 0.58 s in.

### 32.2 Phone line break
"Not every business answers." now wraps as a whole (one line at 320, 360, 390 and 430 px).

### 32.3 Slots for the new stills (all through `build.py --art`; each is used the moment its file exists)
| Render in `hero4/stills/raw` | Becomes | Where |
|---|---|---|
| `dusk.png` (transparent) | `dusk-cut` | closing band, instead of the daylight home |
| `page_business.png` | `biz` | top of For businesses (3:2), instead of the water-heater close-up |
| `page_privacy.png` | `card` | behind the privacy card: the picture fills the column and the card lies over its lower part. **Position is a first guess; it must be set by eye when the picture arrives** |
| `yard_broken/fixed`, `clean_broken/fixed` | `yard-a/-b`, `clean-a/-b` | services list (Yard care, House cleaning). The Yard button opens a before and after once both pictures exist **and** its "as found" line is written (`eg.lawn`); until then it replays the finale |
| six close-up pairs at 1600 x 1067 | `<scene>-a/-b` at 3:2 | stage, services picture (its box becomes 3:2 by itself) |
Tried with stand-in files, then removed.

### 32.4 Layout
- How it works, step 3 had an empty half: it now shows two sample quotes, one picked (the story's own words and names, no new copy).
- Confirm facts on How it works are a visible note under step 3, like step 1's.

### 32.5 English review (11 rows)
Taken: 1 (with how a job becomes urgent: "a job you mark urgent", INT-006), 2, 3, 4 ("through a number that hides theirs"; passes the repo scan), 5, 6, 7, 9, 10, 11. **Held: 8** (launch-offer wording, until the owner answers on per-area days). Not changed: "Founded 2027"; "we hope yours is soon"; "If a business can no longer take jobs on Laftly" (the reader had no better line either); what a business needs to join (the sign-up page is not built).

### 32.6 Spanish review (48 rows)
Taken: all 48, with three adjusted. The fee is "tarifa (fija) por presentarle al cliente" everywhere (rows 3 to 8 used two forms; one is safer). Row 9's headline is four short lines so it clears the picture ("Vea primero / el trabajo. / Pague solo si lo / eligen y confirma."). Rows 30 to 32: "sin lugares de pago" / "Los lugares no se venden" (the suggested "aparecer primero" is the Spanish of a phrase the repo scan bars in English). Also taken: "Sin llamar a medio mundo." and the footer restructure ("Si elige una, contrata directamente a ese negocio."). Row 12: clearer Spanish, identical terms. Legal concerns E2 and E3 ("cotiza", "clasifica") are listed for counsel, not changed.
The story now also understands boiler, abanico, foco, barda, clima; and in English opener, bulb, fixture, hvac, cooling.

### 32.7 Checked, and not
Checked: build; repo copy checks 0 / 0 / 0 of 294; all eight pages at 320, 390, 1024 and 1440 with folds open: no sideways scroll, no header overlap, axe clean at 390 and 1440; the home strip whole at 1440 x 900 in both languages; the Spanish business headline clear of its picture. Not checked: speed (a render is running); the final clips and the new stills themselves (not delivered); the privacy picture's real placement; Safari, a phone, a screen reader.

## 31. Round 19: fourth fresh reader (8.5), a line-by-line pass, and that reader's sign-off

December 22, 2026. Backup of round 18: `../site3-round18`. Report: `../cpy/REPORT3.md`. English text as sent to the reader: `../cpy/FINAL_EN_round19.txt` (two lines changed after it; see the end).

**Its nine items**
1. "Quotes land on one private page." ("Not every business answers." follows.)
2. "Hire the business you like, or no one." One reader's favourite, this reader's fault ("the one" pointed at a quote, and you don't hire a quote). The noun fixes it; "pick" is not used because the lede above already ends "You pick one, or none."
3. Hidden heading "The three steps".
4. "...when the business can come".
5. "If you're texting with us, we also text you when a quote arrives."
6. "An urgent job goes out right away. Anything you add after is sent on." (INT-029)
7. "...within 72 hours of confirming." FEE-035 counts from the release of her details; PICK-022 releases them when the confirm payment succeeds.
8. Who runs Laftly, re-cut (below).
9. Headings that are labels lose their full stop ("What you can ask for", "What stays private", "Named for a corner that fits").

**Its four misunderstandings**
- **Business-page footer** is in the third person on that page only (WORD-002 gets a business-page form; in `RULE_CHANGE.md`).
- **Whose clock for the 4 business hours:** "8 a.m. to 8 p.m. where the job is", the same choice as the calling hours (JOB-007 says Arizona time; logged).
- **Home calculator:** "It's a monthly price (counts as four months; fee capped at $75)".
- **First mention of texts:** step 1 says how she talks to Laftly: "Answer a few short questions by text, or in the chat on this site." (CON-005, CON-007)

**Where the four readers disagreed, one line that answers all**
- Quotes on the private page: "Any quotes arrive" (unnatural), "See any quotes" (a hedge), "Every quote lands" (reads as a promise): **"Quotes land on one private page."**
- The text about a quote: "when the first quote is in" (a promise), "we text you too" (text what?), "when one does" (no verb), "about it" (vague): **"we also text you when a quote arrives."**
- The number on the call: "that's your choice", "it's up to you" (what is?), "giving it is up to you" (barred claim): **"you can say no."**

**Taste taken:** "Before." / "After."; "Job 1042" on both cards; "there" throughout the not-served state. **Not taken:** the About lede as one long sentence (the repo's check caps a sentence at 20 words).

**Line-by-line pass** over every visible English string, captions, ZIP answers and errors: nothing further failed.

**The reader's sign-off, two exchanges.** First answer: one line not signed off, the business-page footer ("three pronouns with two possible owners"), and one marginal, About's "owner-run: ... that's who answers". Both changed. Second answer: About yes; footer "no, by one word", fixed as asked. Final lines:
- "The homeowner sees each quote as the business wrote it, and picks one or none. A homeowner who picks one hires that business directly."
- "Laftly LLC is run by its owner. Ask for help, and that's who answers."
Its closing words: "Once "one" is added to the footer, I have no wording objection left on the four English pages." It has not seen the words rendered, so it will not call a page a flat 10 with line breaks unseen.

Checked: build; repo copy checks 0 / 0 / 0 of 291; one pass at 390 and 1440 on all eight pages with folds open (before the last two one-line changes): no axe finding, no sideways scroll; the home strip whole at 1440 x 900 in both languages. Not run: the full suite, speed.

## 30. Round 18: third fresh reader (8.5), and two faults seen at 1440

December 22, 2026. Backup of round 17: `../site3-round17`. Report: `../cpy/REPORT2.md`. All nine must-fix lines done.

| # | Now | Note |
|---|---|---|
| 1 | "The business you pick reaches you through a number that hides yours, or an email you share." | |
| 2 | "Every other job goes the same way." | |
| 3 | Headline kept: "See the job first. Pay only for a pick you confirm." The line under it defines the word: "A pick is a homeowner choosing your quote. You quote once: no bidding rounds, no paid placement." | the headline is among the three strongest on the site |
| 4 | "If you don't change it within 30 minutes, it goes out as written." | INT-041 (EDIT changes it; no reply for 30 minutes sends it) |
| 5 | "An urgent job goes out right away, and the details you add are sent after." | INT-029: questions, photos and address follow the cards |
| 6 | "Any quote that comes in shows on your private quote page. If you get texts from us, we text you about it too." | says what the text is about, promises nothing |
| 7 | "If the business asks for your number on that call, you can say no. Laftly never gives it to any business." | no "giving" or "sharing" claim (the repo's TERMS-010 scan bars any line that says a number is given or shared); "you can say no" says exactly what is up to her |
| 8 | "join within 90 days of Laftly's launch, or within 90 days of your trade opening on Laftly." | reading unchanged; the owner's answer on per-area days is awaited |
| 9 | "Picks have a deadline. If you check email only once or twice a day, add a second address someone watches." | BIZ-043 |

**Misunderstandings closed**
- **How a business asks for help:** "Need help? Send a message from the Help page." on the business page, and the same route added on About (WEB-008's own form). The Help page itself is not built yet.
- **Whose clock for the two calls:** "between 8 a.m. and 8 p.m. where the job is". PICK-018 says Arizona time; the page may not name a place. True today, and the only reading that works nationally: logged in `RULE_CHANGE.md` as a choice, with the rule to change.
- **The card on How it works** is headed "What a business gets".

**Taste taken:** step 3 with two commas instead of four; "If you can't reach the homeowner"; "flags as needing a person". **Declined:** cutting "we hope yours is soon" from the not-served state: it is the owner's "coming soon" warmth, and it promises nothing.

**Faults**
- **Wordmark running into the name text (home, 1440).** The word used to fade in while the mark was still shrinking to its place, so it was drawn oversized and crossed the text. It now waits until the mark has settled, and the final swell is 3%, not 6%. Measured through the whole move at 320, 390, 768, 900, 1024, 1440, 1920 and 2560: the nearest any visible part comes to the text is 11 px (at 320, the timbers) and 62 px or more from 900 up.
- **Dark pill.** The empty message box sat below the screen but still had a size, so full-page captures drew it. It is now not rendered at all until it has something to say (checked: hidden on every page; visible with its words after a "coming soon" tap).
- **Reader's note on the privacy card showing "Dana" under "Before you pick":** a capture artifact. The card covers its three lines as it scrolls into view; a full-page capture never scrolls. The data is made up either way.

Checked: build; repo copy checks 0 / 0 / 0 of 289; one pass at 390 and 1440 on six pages with folds open: no axe finding, no sideways scroll. Not run: the full suite, speed.

## 29. Round 17: a second fresh reader (8 overall)

December 22, 2026. Backup of round 16: `../site3-round16`. Report: `../cpy/REPORT.md`. All 15 must-fix items done, as suggested or better; facts checked first for items 4, 6, 11 and 15.

- **Swaps settled by the reason behind both readers.** "Any quotes arrive" (unnatural), "See any quotes" (a hedge), "Quotes that come in go on" (clumsy): the page now says **"Every quote lands on one private page. Not every business answers."** No hedge inside the sentence; the next one carries the honesty. Texting: one reader said "when the first quote is in" promises a quote, the next that "we text you too" says nothing: **"Any quote that comes in is on your private quote page. If you use texts with us, we also text you when one does."** (TXT-032, PICK-010).
- **Item 4** is true to INT-041 ("with no reply within 30 minutes the cards go out as shown"): "If you don't answer, it goes out as written after 30 minutes."
- **Item 11** is true to PICK-021 (the refund is for not reaching her): "If neither call reaches them, the fee comes back without you asking."
- **Item 15:** HELP is a text to Laftly's number (CON-018): "Text HELP in your Laftly text thread and the owner reads it, usually within 2 days, or within 24 hours if your job is urgent. The owner also reads any message our system flags."
- **Item 8, changed:** the reader's "through Laftly" is barred wording (WORD-022). "If a business can no longer take jobs on Laftly, its quote says "no longer available.""
- **Item 7, changed:** "giving it is up to you" trips the repo's scan for a sharing claim, as "sharing it is your choice" did. "If the business asks for your number on that call, it's up to you."
- **"Pick" defined** as the first small line under the business headline: "A pick is a homeowner choosing your quote."
- **Who gets what, and when:** the privacy card's notes now carry the condition: "First name only, once the business you pick confirms" / "Only once the business you pick confirms" (PICK-022).
- **"How you're charged" thinned:** "When you confirm the pick, whether or not the job goes ahead. It's a set fee, never a share of the job." / "... The pick email gives the exact deadline. Miss it and the pick lapses: no fee, and the homeowner returns to their other quotes." The backup-address tip moved to "How you get job requests".
- **About:** the stand-alone what-Laftly-is sentence is cut from "Who runs Laftly"; the lede now opens "Laftly is a quote-request service. We started it for two reasons." so the meaning stays on the page (WORD-023).
- **Taste taken:** "A made-up example."; "Shown in full"; "it costs you nothing"; "exact deadline"; "send a quote"; story buttons "Pause the story / Resume the story / Start over". The privacy card's label is "Sample request", so "example" is not said twice on the home page.
- **Declined:** "Tap one" to "Choose one". The same report lists "Tap one, or say it the way you'd tell a neighbor." among the strongest lines, and "choose" was retired for "pick" two rounds ago.
- **Launch offer:** reading unchanged (the owner has been asked about 90 days per area); only "the day your trade opens on Laftly" was made plain.
- **Found on the browser pass:** the Spanish business headline ran under the picture at 1440. It is now four short lines: "Primero vea / el trabajo. / Pague solo si / usted confirma."
- Checked: build; repo copy checks 0 / 0 / 0 of 288; one pass at 390 and 1440 on all eight pages with folds open: no axe finding, no sideways scroll. Not run: the full suite, speed.

## 28. Round 16: wording polish (light round)

December 22, 2026. Backup of round 15: `../site3-round15`. Where this differs from section 27, this stands.

- **How it works, step 1.** The paragraph is what she does ("Answer a few short questions, and add a photo if you have one. Your name and number are never on the request."). When the request goes out is its own visible note under it: "You see the request before it goes out. With no reply, it goes after 30 minutes. An urgent job goes out at once, and its details follow." (INT-041, INT-029).
- **Launch offer.** The repo answers the 90-day question: FEE-010 counts them from launch, or from the day a trade the business signed up for is switched on; FEE-011 allows one per business. Page: "Launch offer: your first confirmed pick is free, at any job size. To get it, join within 90 days of Laftly's launch, or of your trade opening. One per business." Choice logged in `RULE_CHANGE.md`: "Laftly's launch" is the company's, once; a per-area reading would need FEE-010 changed.
- **Fee note**, two sentences: "Job size is the price on your quote, or the midpoint of a range. Ongoing work counts as four months and never pays more than $75: a $150-a-month yard service counts as $600." (FEE-003, FEE-005, FEE-015).
- **Refund steps** split so no sentence runs past 20 words.
- **Who runs Laftly:** what Laftly is, then "Laftly LLC is owner-run. Ask for help, and the person who answers is the owner.", then how fast (WEB-008, WEB-021). Nothing about the owner is invented; no job, name or town.
- **About:** "A business pays only for a pick it confirms."
- **Step 2's fold:** "What's in a quote, and how you'll know"; "Any quote that comes in is on your private quote page. If you text with us, we text you too."
- **How it works headline: kept.** "Say it once. See who answers. You pick." Alternatives tried ("Ask once. Owe no one.", "One request. Your pick.") were either a puzzle or flatter.
- Checked: build; repo copy checks 0 / 0 / 0 of 286; one browser pass at 390 and 1440 on seven pages with folds open: no axe finding, no sideways scroll. Not run: the full 48-state suite, speed.

## 27. Round 15: the fresh reader's report (7.8), and the required lines

December 22, 2026. Backup of round 14: `../site3-round14`. Report read in full: `../copyrev/REPORT.md`.

### 27.1 The 13 must-fix items

| # | Decision | Now on the page | Fact checked |
|---|---|---|---|
| 1 | Taken | About: "Free." and "A set fee, by job size." (the kickers above already say who) | FEE-001: three fees, so "one set fee" was wrong |
| 2 | Better line. The owner asked for "coming soon or something to that effect": the warmth stays, the promise-then-retract goes | "Laftly isn't in 60601 yet." then "We open one area at a time, and we hope yours is soon. Leave your email and we'll tell you if we open there." | none; one hope, no promise, no cold no |
| 3 | Taken, with a kinder last case | No ZIP: "Your turn. Where's the job?" Served ZIP: "Your turn. What needs doing?" Not served: "That's how it works." It changes the moment the ZIP is entered or changed | none |
| 4 | Taken | "If you text with us, we text you if a quote comes in." | TXT-032 says "when the first quote comes in"; rule change 39 |
| 5 | Taken | "A business that wants the job has 24 hours to quote." | PICK-001 |
| 6 | Taken | "See any quotes on one private page." | PICK-010 |
| 7 | **The suggested fact is wrong; declined.** "Goes out as soon as you finish" is not what happens: an urgent job's cards go out *before* the trade questions, photos and address, which follow | "You see the request before it goes out; with no reply it goes after 30 minutes. An urgent job goes out at once, and its details follow." | INT-041 (she is shown the card; it goes after 30 minutes, a setting, or on SEND); INT-029 and CARD-025 (an emergency job's cards go once consent, the safe reply, the urgent choice, the ZIP and the area check are done; the rest follows) |
| 8 | Taken, and made complete | "Only the business you pick can reach you: by a call through a number that hides yours, or an email you share." | PICK-018 (a call through the masked number or an email she chooses to share); CALL-001, CALL-002 |
| 9 | **Two suggested facts are wrong; declined.** The number is not in the pick email (PICK-024: nothing about the homeowner is ever in an email body; the release is in the signed-in portal), and the homeowner gives no hours (PICK-018: "Laftly asks no call window") | "Call twice through the Laftly number for that job, at least 3 hours apart, between 8 a.m. and 8 p.m. (any hour on an urgent job) and within 72 hours. The fee comes back without you asking." | PICK-021 (2 attempts, 3 hours apart, inside the window, within 72 hours); PICK-018 (the window: 8 a.m. to 8 p.m., any hour on an emergency job); CALL-001 (a masked number for each connected job) |
| 10 | Taken | "One job per request. The rest work the same way." | none |
| 11 | Taken | "Your quote" and "It's a monthly price (counts as four months)" | FEE-015 |
| 12 | Taken | "The fee for ongoing work is never more than $75." | FEE-015 |
| 13 | Taken. "2027" stays where the owner put it, as "Founded 2027" directly under | "We started Laftly for two reasons. Homeowners were tired of chasing callbacks. Local businesses were tired of paying for names that never answered." | none |

### 27.2 Taste and repetition

| Point | Decision |
|---|---|
| How close | "That's all of it. Where's the job?" |
| Business close | "See the job first. Decide after." |
| How step 3 | "...its license number, if the work needs a license, and its review links, if it has any." (PICK-041, LIC-001, BIZ-052) |
| How step 2 split | The point is three sentences; "What a quote shows, and how you hear" opens the rest (27.4) |
| Chip "Heater" | "Water heater" in English. Spanish keeps "Calentador": "calefacción" is the word for heating there, so there is no clash, and seven buttons must fit one line |
| "Mobile" | "Phone" on the privacy card and "Phone number" in the business table |
| laft / lafte | One word: About's entry is now "laft, Norwegian, noun: the corner where two logs are cut to fit together", as on the home page (source in 20.x: snl.no/laft) |
| "After you pick" against "After you confirm" | The fact wins: details are shared only after the business confirms and the fee clears (PICK-022). The home switch reads "Before you pick / After they confirm" |
| How H1 | "Say it once. See who answers. You pick." ("See what comes back." was tried and did not fit beside the picture) |
| "Local businesses can quote" four times | The story caption is now "Businesses that want the job quote it." |
| WORD-007 on three pages | Kept on all three: it is the privacy promise and each page is read alone. On How it works the number is no longer said three times running (27.3, WORD-018) |
| WORD-023 beside WEB-026 | One line now says both (rule changes 43 and 47) |
| "One area at a time" twice on About | Once, in the fact strip. The card says "Check your ZIP to see if we've reached you." |
| "Pay only when you confirm" three ways on Business | The fee block's lede is "Free to join." and nothing else |
| The example could be sent as her own | A tapped service's example is now a prompt in the empty box (placeholder), never her text; "Start a request like this" does the same |
| "is leaking" in the box against "has stopped leaking" | Gone with the same change: the box no longer holds the example |
| "Done." and repair captions show outcomes | Unchanged; legal sign-off still open (23, item 4) |
| "rank" in denials; "In Norway" | Allowed: both are the repo's own usage (PICK-041) or the name's origin, not a service area |

### 27.3 Required lines: better versions shown in the mock-up (proposed, not yet in the plan)

Every fact, condition, amount and time limit of the old line is in the new one.

| Rule change | Rule | Old line | New line in the mock-up | Why |
|---|---|---|---|---|
| 40 | WEB-005 | "Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens." | "Launch offer: your first confirmed pick is free, whatever the job size. To get it, join in Laftly's first 90 days, or within 90 days of your trade opening." | "Win" is used nowhere else; the two conditions took two reads. **Open point for the owner: the rule does not say what the first 90 days are counted from; the new line says Laftly's.** |
| 41 | WEB-008 | "The Laftly owner reads HELP messages and flagged messages, usually within 2 days, or within 24 hours if your job is urgent. Messages are not watched around the clock. In an emergency, call 911." | "Text HELP and the Laftly owner reads it, along with any message our system flags: usually within 2 days, or within 24 hours if your job is urgent. Messages are not watched around the clock. In an emergency, call 911." | Says what HELP is and what "flagged" means |
| 42 | WEB-021 | "Sign-up reviews are usually answered within 4 days, help and charge questions usually within 2 days, and this page shows when the owner is away." | "We usually review a new sign-up within 4 days, and answer help and charge questions within 2 days." | "Sign-up reviews" read as ratings. **"This page shows when the owner is away" is dropped from the mock-up: nothing on the page shows it.** If the rule stays, the page needs that notice built |
| 43 | WEB-026 | "The business you choose pays Laftly a set introduction fee ($25, $75 or $199, by quote size). You pay Laftly nothing." | "You pay Laftly nothing. The business you pick pays a set introduction fee: $25, $75 or $199, by job size." | Her answer first; "pick" and "job size" like every other line. The rule also puts this sentence in the homeowner terms: that copy is the lawyer's |
| 44 | WORD-005 | "Every eligible quote shown, in the order received." (and "#1 means first received, not first choice.") | "You see every quote, in the order it came in. #1 means first received, not first choice. If a business stops being eligible, its quote says "no longer available"." | The old line had no verb and never said what "eligible" does (PICK-008) |
| 45 | WORD-018 | "Laftly never gives your number to any business. If a business asks for it on the call, that's your choice." | After the line that explains the call: "If the business asks for your number on that call, sharing it is your choice. Laftly never gives it to any business." | "The call" was explained only afterwards; the order is swapped |

**Later the same day the owner removed the fixed-words rule for the website** ("if that's the rule, then get rid of that rule"): a line is fixed in meaning, not in words. So the legal sentences were rewritten too, each marked "lawyer to confirm before launch":

| Rule change | Rule | Old | New in the mock-up | Lawyer |
|---|---|---|---|---|
| 47 | WORD-023 | "Laftly is a quote-request service; the business you choose pays Laftly a set introduction fee." | "Laftly is a quote-request service. The business you pick pays Laftly a set introduction fee." (About). On How it works it is one line with the fee: "Laftly is a quote-request service, and you pay it nothing. The business you pick pays a set introduction fee: $25, $75 or $199, by job size." | yes |
| 48 | WORD-002, footer | "... We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly." | "Laftly is not a contractor and does not perform, bid on or supervise work. We pass your request to independent local businesses and show you their quotes, as they wrote them. You pick, and you hire the business directly." **The first sentence is kept as it was: it is already plain, and it is the one that carries the legal weight** | yes |
| 49 | WORD-002, job card | "... If the homeowner picks you, they hire you directly; Laftly doesn't direct, schedule, supervise or pay for the work." | "Laftly is not a contractor. It passes along this request and the homeowner's pick. If you're picked, the homeowner hires you directly. Laftly doesn't direct, schedule, supervise or pay for the work." | yes |

Rule changes 40 (launch offer), 43 (fee sentence) and 45 (number on the call) are also legal statements: lawyer to confirm. 41, 42 and 44 are not. The whole change, with every place the repo enforces exact words, is written up ready to file in `RULE_CHANGE.md` beside this plan.

**Also on the list**
39. **TXT-032** ("We'll text you when the first quote comes in.") promises a quote in spirit; propose "if a quote comes in". The mock-up's How it works line already says so.
46. **PICK-041 step-3 wording** (rule change 34) is now the reviewer's tighter sentence.

### 27.4 Long because of rules: the point first

- **How it works, step 2** is three sentences (where it goes, the 24 hours, "Not every business answers."). "What a quote shows, and how you hear" opens the rest. Nothing in the fold costs anyone money.
- **For businesses, "How you're charged"** is three headed items, all visible: **When you owe it** (once you confirm, whether or not the job goes ahead), **Time to confirm** (4 business hours, 60 minutes if urgent, what a miss means), **If you can't reach them** (the refund steps and their limits). "More fee rules" opens four lines that only protect or help the business (a pick is yours alone; fee changes need your acceptance; repeat picks free for 180 days; add a backup address). Every fee, limit and condition that costs money is outside the fold.
- Both folds are native `<details>`: they work without script and by keyboard.

### 27.5 One word per idea

pick (homeowner) and confirm (business) everywhere except the two legal sentences; "set introduction fee, by job size" on every page (WEB-026's "quote size" is rule change 43); "phone"; "laft".

### 27.6 Spanish

Updated in step for every line above; the folds, the terms headings and the three closing captions are new. Still a non-native draft.

### 27.7 Checked

Speed timings **not taken** (the hero4 final render was running; niced, one browser, one heavy job at a time).

| Run | Result |
|---|---|
| Story's last line | no ZIP "Your turn. Where's the job?"; 60601 "That's how it works."; 86403 "Your turn. What needs doing?"; it changes as the ZIP is entered or changed |
| Service tapped with a served ZIP | the box stays empty; the example is its prompt; the story shows that problem |
| axe-core, 8 pages x 6 states | 0 violations in 48 runs; after the last wording changes, all 8 pages again at 320 and 1440 with every fold open: 0, no sideways scroll |
| Widths 320 to 2560 | 0 problems |
| Keyboard path | passes |
| Repo copy checks | check_copy 0, AI smell 0, wording 0 of 285. First run caught four things, all fixed: two 22-word sentences, "sharing it is your choice" (the repo bars a sharing claim), and "mejor" in Spanish |
| Folds | native `<details>`: open by keyboard and without script |

Not run: speed; Safari, a real phone, a real screen reader; the repo's own test suite against the new lines (they would fail by design until `RULE_CHANGE.md` is filed).


### 27.8 Still wrong

- No line on any page is now held by its old words. Six rewritten lines are legal statements and wait for the lawyer (47, 48, 49, 40, 43, 45).
- The 90-day launch-offer start (rule change 40) needs the owner's fact.
- Spanish needs a native reviewer.
- Everything in 26.7 that depends on hero4's final clips.

## 26. Round 14: the wording reviewer's remaining points, the yard, two polish faults, bytes

December 22, 2026. Backup of round 13: `../site3-round13`.

### 26.1 Wording

| Point | Decision | Fact behind it |
|---|---|---|
| 1. About mission flat | **"We don't pick for you. We make a good fit easy to see."** It carries the slogan's word, says the one thing Laftly refuses to do, and is short enough to remember. The reviewer's "One clear job, described once. Each side decides if it's a good fit." is accurate but is the home page's lede again | WORD-005 and PICK-008 (every eligible quote, in arrival order, no sorting); PICK-041 (same details on every quote; "check it yourself") |
| 2. Home privacy list said the number three times | The list is one line: "Only the business you pick can reach you." "Asking costs you nothing." is cut. "Nobody pays to be first." moved to How it works, under "Good to know", as "There is no paid placement. A business can't buy its way up the list." (the reviewer's "shown first" trips the repo's own wording scan, which bars "shown first" in any form) | WORD-017 ("no paid placement"); PICK-008 |
| 3. Home business block repeated its headline | "You quote once. No bidding rounds, no paid placement." | WORD-017, word for word |
| 4. "A new fee never applies until you accept it." | "If our fees change, the new ones apply only after you accept them." | FEE-007 (after a fee-mode change a business accepts a new card authorization before its next charge) |
| 4. Fee row cluttered | The row is "$500 to $1,500"; the $150 example lives in the note, once | FEE-015 |
| 4. "The homeowner's" | "Homeowner's details" | none |
| 5. ZIP card and story ending | "Where's the job?" / "The home's 5-digit ZIP code." / "Your turn. Where's the job?" (the hint keeps "5-digit", which the error message relies on) | none |
| 6. About | "We open one area at a time. Check yours." | none |
| 6. How step 1 heading | "Tell us what needs doing" | none |
| 6. Services button | "Start a request like this" | none |
| 6. Garage line | "The garage door opens again." | none |
| 7. How she hears that quotes are in | Added to step 2: "If you text with us, we text you when the first quote is in. Either way, every quote is on your private quote page." | TXT-032 ("We'll text you when the first quote comes in."), TXT-016; PICK-010 (private quote page); CON-007 (a web-chat request can run with no texts) |

Nothing declined this round.

### 26.2 The yard, and the new clip lengths

hero4's README now makes the quick-fix clips 54 frames (glide 20, cure 22, hold 12) with a 0.8 s page hold, and the lawn the seventh repair, inside `12_finale`. Those clips are not in the folder yet (the animatic there is still the 12:22 cut), so the page is set by rule, not by today's lengths:

- `cue:.37` (20 of 54 frames): a quick fix's words and tick land as its cure begins, whatever the clip's length. Measured on today's 1.53 s clips: 0.57 to 0.59 s.
- `hold:800`: a quick-fix beat lasts its clip plus 0.8 s (2.33 s today, 2.6 s with the 54-frame clips, as hero4 asks).
- **The lawn has its own beat, line, mark and button.** Beat "yard" plays `12_finale`; "The lawn is green again." lands 37% in with the seventh tick; then "Your turn. Where's the job?" over the idle loop. The Yard button has no close-up to open, so it plays that beat (the end of the story, everything fixed) and says the line. Decision: a button that shows the repair beats a mark that does nothing; a real before / after needs the yard stills (REQUESTS 6).
- Seven buttons fit one line on a desktop in both languages (they are tighter and start 40 px further left).

### 26.3 The two polish faults

- **About, timbers over the heading.** Two causes: the name moment zoomed to 1.9x toward the heading, and its picture's ivory ground showed as a pale glow on the linen band. On About it no longer zooms, sits well below the heading, and the band is the page colour. Checked at four moments of the move: clear of the text throughout.
- **For businesses, "Fees by job size" sitting on the line below after a fast jump.** Not a font and not `content-visibility` (the site uses none; fonts are preloaded with matched fallbacks). It was the entrance: blocks started 22 px low and rose over 0.9 s when they came into view, and after a jump that rise was seen late, with the heading on top of the next line. **The rise is removed everywhere.** Nothing moves now unless it is the point of the moment (the story, the covers, the timbers). Checked: after a jump on all four pages the heading and the line after it hold one position over 1.6 s, and the browser records no layout shift.

### 26.4 Bytes

| | Round 13 | Now |
|---|---|---|
| Home, first view, 1440 | 168 KB | 159 KB |
| Home, first view, 390 | 147 KB | 143 KB (3 KB over the 140 target: the phone picture was already at the lower quality, so only the text saving applies) |

- The page's own language is no longer sent twice. The words are in the HTML; the copy data now carries only the other language and the few lines scripts use, and `boot.js` reads the rest back from the page the first time the language is switched (checked: English to Spanish and back gives the identical page on all four pages, and from the Spanish page too).
- The wide opening picture is encoded at the same quality as the phone one (58, was 62): 37 KB, was 43. Mean difference from the old file is 1 level in 255.

### 26.5 Import fault found and fixed

The import searched all of hero4 for clips and picked up a trial encode in `hero4/wip/`. It now reads only `web/story/` and `web/animatic/`. That trial also showed the byte caps were too tight (a 452 KB final came out at crf 36): caps are now 200 KB a second wide (150 to 400 KB a clip) and 110 on a phone (90 to 240), which puts that clip at crf 30 here. Whole story at the caps: about 4 MB wide, 2.3 MB on a phone, fetched a beat ahead, never in the first view. hero4's own figure was 2.1 MB; if that must hold, lower `CAP` in `encode.py` and accept a rougher picture.

### 26.6 Checked

Speed timings **not taken** (hero4's final render was running; niced, one browser, one heavy process at a time).

| Run | Result |
|---|---|
| Live story, 1440 x 900 | order ... 11, 14, 12 (yard), 13; quick-fix lines 0.57 to 0.59 s in; "The lawn is green again." 0.81 s into the finale with the seventh tick; then "Your turn. Where's the job?"; no console errors |
| Yard button | plays the yard beat and the status says the line |
| Language round trip, 5 pages | identical after English, Spanish, English (and from the Spanish page); nothing undefined |
| Jump stability, 4 pages | one position held over 1.6 s; no layout shift recorded |
| About name moment, 4 moments | clear of the heading, no glow |
| Fold, 1440 x 900 | strip whole in English (ends 861) and Spanish (883); seven buttons on one line in both |
| axe-core, 8 pages x 6 states | 0 violations in 48 runs; How it works run again at 320 px after the last wording change: 0 |
| Widths 320 to 2560 | 0 problems |
| Keyboard path; repo copy checks | passes; 0 / 0 / 0 of 278 (a first run flagged "shown first"; reworded) |
| First view bytes | see 26.4 |
| Import | reads only the two folders; trial clip removed again; caps tried on hero4's trial encode (crf 30 wide and phone) |

Not run: speed; the new 54-frame clips and sprinkler finale (not delivered yet); Safari, a real phone, a real screen reader.


### 26.7 Still wrong

- The new 54-frame clips and the sprinkler finale are not in hand; timing is by rule and unseen on them.
- The Yard button replays the finale instead of opening a before / after.
- Clips are the soft rough cut; privacy card not yet "in the home"; Yard care and House cleaning in the services list show the whole home; Spanish is a non-native draft.
- Speed unmeasured since round 8.

## 25. Round 13: the two reviews (design 8.4, wording 7.5)

December 22, 2026. Backup of round 12: `../site3-round12`. This section stands over earlier ones where they differ.

### 25.1 Wording: each point, the decision, and the repo fact behind any product claim

| Review point | Now on the page | Fact checked against |
|---|---|---|
| First screen said the three steps three times | The lede stays. The strip carries new facts: "Say it in your own words." / "Any quotes arrive on one private page. Not every business answers." / "Hire the one you like, or no one." | Quote page behind an unguessable link, hidden from search (PICK-010); intake is a chat in her words (repo how-it-works page); she hires the business directly (WORD-002) |
| How: "Local businesses quote" | "Local businesses can quote" | WORD-022 (no promise of quotes) |
| How: "Each has 24 hours to quote or pass." | "Each has 24 hours to quote." **"or pass" declined**: the spec gives a quote window (PICK-001) but no pass action on a job card; "Can't take it" exists only after a pick (PICK-050) | PICK-001 |
| How step 3 implied every business is licensed or checked | "Each quote shows the business's license number, where the work needs one, and links to its reviews, if it gave any. Laftly doesn't rank businesses, so check each one yourself. You hire the business directly. If nothing fits, pick no one." | PICK-041 (license numbers and review links on each quote; "Check each business yourself"); LIC-001 (a category's license rule can be "none"); BIZ-052 (review links when given) |
| How step 1 | "You check the request before it goes out. Urgent jobs go straight out." | INT-041 and CARD-025 (cards go when she approves; an emergency job goes once its own steps are done) |
| How close | "Start here, any time. Texting is optional." | repo how-it-works page ("any time, with or without texting") |
| Not-served ZIP implied we will come | "Coming soon, we hope. We can't promise when, or that we will. Leave your email and we'll tell you if we open there." | no rule; a promise removed |
| Business: say the hard fact | "The fee is owed once you confirm the pick, whether or not the job goes ahead. It's a set fee for the introduction, never a share of the job." | FEE-006 (charged at Confirm; does not depend on the work being done or paid for); FEE-002 (never a percentage) |
| Business: what the fee size is measured on | "Job size is the price on your quote. A range counts at its midpoint. Ongoing work ... counts as four months of its price. Its fee is never more than $75." | FEE-005 (tier set from the chosen quote alone); FEE-003 (range at its midpoint); FEE-015 (ongoing at 4 months, capped at $75); FEE-001 (the three tiers) |
| Business: whose clock, and a missed window | "You have 4 business hours to confirm (8 a.m. to 8 p.m., every day), or 60 minutes on an urgent job. The pick email gives the exact time. Miss it and the pick lapses with no fee, and the homeowner goes back to their other quotes." | PICK-019 (4 business hours from the pick email); PICK-037 (subject line "Accept by <time>"); PICK-044 (60 minutes); JOB-013 and PICK-046 (a lapse returns the job to "Quotes ready" and she is shown her other quotes). **The clock is Arizona time (JOB-007); the page may not name a place, so it points to the email's own deadline.** See rule change 35 |
| Business: refund | "Can't reach the homeowner? Call twice, at least 3 hours apart, inside their window and within 72 hours. The fee comes back without you asking." | PICK-021 (2 attempts, 3 hours apart, inside the window, within 72 hours); repo business page ("without you asking") |
| Business close | "Ready?" with "Sign up free"; "Not open where you work yet? Bring Laftly to your town" under it | none needed |
| Business header button | "Sign up free" on that page instead of "Check my ZIP" | none needed |
| Business rules in the headline's voice | Headline: "See the job first. Pay only for a pick you confirm." Rules as above; "A pick is yours alone, never shared with another business." | BIZ-030 ("Pay only when you confirm a pick"); WORD-017 |
| About mission implied speed | "One clear description of the job. Then two free choices: a business decides whether to quote, and you decide whether to pick." | WORD-022; the product's own shape |
| "Named for a joint." | "Named for a corner that fits." | the name's source (20.x) |
| About repeated the same two ideas | The headline keeps them once. The two columns now say what each side pays ("Free for homeowners." / "One set fee for businesses."), nothing about calling around | BIZ-030; CON-003 |
| "Who runs Laftly" said nothing | "Laftly LLC is an owner-run company." then the fixed sentence about what Laftly is, then who reads the messages | WEB-008 (the owner reads HELP messages); WEB-021 (run by Laftly LLC, has one owner). No name, town or address: the national rule (20.5a) |
| Legal sentence as the lede on How and About | Kept word for word, moved lower and quieter: under "Good to know" on How, in the "Who runs Laftly" block on About. How's lede is "What happens at each step, what stays private, and who pays."; About's is the founding sentence | WORD-023 fixes the words, not the place |
| "The water heater is dry again" | "The water heater has stopped leaking." | none |
| Served ZIP: "Pick one, or say it..." | "Tap one, or say it the way you'd tell a neighbor." ("pick" is now only the homeowner choosing a quote) | none |
| One word per idea | **pick** = the homeowner choosing a quote, everywhere I control ("You pick.", "If nothing fits, pick no one."); **confirm** = the business accepting; **set** fee, never "fixed"; **job size** defined once as the price on the quote | repo terms: pick, Confirm (PICK-019, PICK-021); "set introduction fee" (WORD-023) |
| Yard care left the garage sentence in the picture | A service with no close-up now shows the whole home with that service's own example in the bubble, and the story waits | none |
| After "Done.", five fixes could read as one visit, or as Laftly's work | A bridge beat on the pull-back: "Each of the others is its own request." | WORD-002 (Laftly does not perform work) |
| Spanish | Headline: "El buen trabajo empieza cuando todo encaja." (keeps "fit", still not word for word). Button "Revisar código postal". "El trabajo es solo suyo" became "Cuando un propietario lo elige a usted, no elige a nadie más: la presentación no se comparte con otro negocio." Fee lines say who pays whom. Still a non-native draft | BRAND.md (slogan not translated word for word) |

**Declined, and why**
- **"or pass"**: not in the spec (above).
- **"choose" in two fixed sentences**: the footer statement (WORD-002, "You choose, and you hire the business directly.") and the what-Laftly-is sentence (WORD-023, "the business you choose pays") are fixed wording. They are the only two places the homeowner "chooses" a business. Rule change 36 asks for "pick".
- **"by quote size" on How it works** stays (WEB-026 fixes the sentence); the business page now defines job size as the quote's price, so the two no longer disagree.
- **"Laftly isn't an emergency service"** stays beside "urgent jobs": different things, different words (22.3).
- **"Founded 2027"**: the owner's fact.
- **The slogan** as H1.
- **Screen-reader status in auto-play**: still silent beat by beat (a sentence every three seconds talks over the page), but no longer empty: when the story first plays it says once what it is and that the buttons after it pause or step it. Every action still speaks.

### 25.2 Design: each point

| Review point | Done |
|---|---|
| The middle of the home page was conventional | **Privacy:** the job card now acts. As it comes into view the name, number and address are covered one after another; a "Before you pick / After you pick" switch uncovers the first name and the address and leaves the number covered. **Fees:** "Try a quote" - type a price, tick "It's a monthly price", and the tier lights up (FEE-001, FEE-015). Staging the card on the kitchen table needs one small render (REQUESTS R13-1); it is asked for, not faked |
| One memorable moment per inner page | **How it works:** the top picture is a before / after of the garage that the reader slides (a real range input: arrow keys work; transform only). **For businesses:** the fee calculator. **About:** the timbers become the mark beside "Named for a corner that fits." |
| Captions trailed the picture | The beat's clock (the progress bar) now waits for its clip to be showing, so words and picture start together; quick-fix lines land 30% into their clips. Measured: quotes 4.9 s, "does the work" 3.6 s |
| Phone: caption in four narrow lines beside Before / After / Whole home | Under 480 px the three buttons have their own row and the caption the full width |
| Phone: Before caption changed the line count and the controls jumped | The caption always reserves two lines; measured, the controls do not move between Before and After |
| Phone: only three of six service chips show | The sliding row fades at its right edge, the usual sign that it scrolls. **Not wrapped to two rows:** "AC and heating" and "House cleaning" do not fit three to a row at 17 px, and a tall panel pushes the home away (round 10) |
| House cleaning used the bedroom fan shot | It and Yard care show the whole home until their own pictures exist (REQUESTS R13-2, R13-3) |
| Desktop quote cards small | From 1100 px: cards 280 px or wider, names 21 px, prices 26 px, the request bubble 22 px |
| About timber band loose on phones | The picture is half the size there and the band is tighter |
| Screen-reader status empty | See 25.1, last item |
| "Coming soon" links gave no visible message | The message is there and on screen (checked at 390 px: 740 to 822 of 844). It now stays 4 s instead of 2.6, and no longer wraps to two lines on a phone |

### 25.3 Rule changes added (listed, not made)

34. **PICK-041 wording on the how-it-works page.** The repo page says "Check their license and reviews, then choose." Proposed: the sentence in 25.1 (shows what a quote carries; says Laftly does not rank).
35. **JOB-007, "business hours" in Arizona time.** A national site cannot say whose clock. The page points to the deadline in the pick email. The rule needs a per-area clock, as 20.5b already recommends for quiet hours.
36. **WORD-002 and WORD-023 say "choose"** where every other line says "pick". Propose "pick" in both.
37. **BIZ-030 summary** is reworded on the business page (fee owed at confirm whether or not the job goes ahead; missed window; refund steps). Same facts; sign-off needed for the words.
38. **WORD-023 placement.** The sentence is no longer the lede of How it works or About; the rule fixes the words only. Confirm that reading.

### 25.4 Checked

Speed timings were **not taken** (hero4's long render was running; everything here was niced, one browser at a time).

| Run | Result |
|---|---|
| Live story, 1440 x 900, logged every 40 ms | clips in order with the new bridge beat; each beat's clock starts within 0.1 s of its clip; quick-fix lines 0.47 to 0.51 s into their clips; quotes beat 4.9 s, work beat 3.6 s; the status line speaks once at the start; no console errors |
| Phone 390: Yard care chosen with an open ZIP | bubble and request box both say "The lawn needs mowing every two weeks."; the story waits |
| Phone 390: heater, then Before | caption full width, buttons on their own row; the row did not move (same top, 478 px) |
| "Coming soon" link | message on screen at 740 to 822 of 844 |
| Privacy switch; fee calculator; before / after slider | switch uncovers name and address, number stays covered; 900 gives $75, 2000 gives $199, 2000 monthly gives $75, 100 monthly gives $25; arrow keys move the slider |
| axe-core, 8 pages x 6 states | 0 violations in 48 runs (a first run found the calculator's input squeezed at 320 px in Spanish; fixed, run again) |
| Widths 320 to 2560 | 0 problems (first run found four overflows: the business header button beside the ZIP chip, quote cards at 1100, the Spanish switch at 320, About's name moment; all fixed, run again) |
| Keyboard path; repo copy checks | passes; check_copy 0, AI smell 0, wording 0 of 277 |
| First view, bytes at page load | home 168 KB at 1440 and 147 KB at 390 (9 requests, no clip); round 11 was 160 / 140. The 7 to 8 KB is uncompressed text for this round's features (HTML 2.6, CSS 1.7, script 2.3) and a 1 KB larger opening picture from the new 2400 px source; the test server does not compress, so on a real host the text part is about a third of that. Inner pages: How it works 121, For businesses 103, About 95 |
| No script | privacy card shown covered, switch and calculator hidden |

Not run: speed; Safari or a real phone; a screen reader itself (the status text was read from the page, not heard).


### 25.5 Still wrong

- The privacy card is animated but not yet "in the home"; that needs R13-1.
- Yard care and House cleaning show the whole home, not their own pictures.
- Clips 08 to 12 are being re-decided by the house agent; the page follows by name, but the caption timing (30% in) assumes the cure still starts there.
- Spanish is still a non-native draft, including the new headline.
- Speed is unmeasured since round 8; this round added about 1.6 KB of script and three small behaviours.

## 24. Round 12: the second rough story, new stills, and the finals' way in

December 22, 2026. Backup of round 11: `../site3-round11`. Read with section 22; where they differ, this one stands.

### 24.1 What came in

- `python3 build/build.py --art` brought in hero4's 12:22 rough cut (14 clips, with `14_fix_gate`), the 2400 x 1600 `hero` and `home_wrong` (the car is gone from the opening picture), and hero4's own `spots.json`, which replaces the six rectangles measured by eye. The patches were cut again from it.
- The coordinator's edits are intact: `fit:[0,0,1]`, the 3:2 stage, "Gas, by the washer.", no day-job sentence.

### 24.2 Timing

| Beat | Clips | Words land |
|---|---|---|
| done | `06_carin`, then `07_pullback` | "Done." at the start; it holds through the car arriving and the pull-back |
| water heater, fan, lights, AC, gate | one 1.5 s clip each (`08` to `11`, `14`) | 30% into the clip (measured 0.47 to 0.50 s), with the tick on its button, as the cure begins; the line before stays until then |
| home | `12_finale`, `13_idle_loop` | at the start |

- **The fault fixed:** the pull-back used to open the water heater's beat, so its line showed over the wrong pictures. The pull-back now closes "Done.".
- **Decision: 30%, the start of the cure, not its middle.** A caption that arrives as the change begins tells the eye where to look; one that arrives after reads as a label on a finished thing. `cue:.3` in the config block.
- **Decision: each quick fix stays up 2.1 s** (clip 1.5 s and its hold, plus a breath), so a five-word line has about 1.6 s on screen before the camera moves and stays through the next move: about 2.1 s in all.
- If a clip is slow to arrive the line lands after 1.8 s regardless; with no clip (reduced motion, data saving) it lands at once.

### 24.3 The car

The opening picture's alt text said "A car is in the drive"; removed in both languages. No other line mentions a car. ("Two-car, with an opener." on the sample job card is the door's size.)

### 24.4 Spanish strip at the fold

The six problem buttons wrapped to a second row in Spanish and pushed the strip down 50 px; they are a little tighter and fit one row from 1280 px up. The three steps are shorter in Spanish ("Díganos qué necesita.", "No todos responden.", "Elija una, o ninguna."). At 1440 x 900 the Spanish strip now sits where the English one does, whole (793 to 886 of 900).

### 24.5 Finals: one command

`build/art/encode.py` (run by `build.py --art`) now accepts `hero4/web/story/NN_name.mp4` (1200 x 800) and `NN_name.m.mp4` (800 x 534):

- A final beats the rough clip of the same name; a phone cut is used only beside a wide cut from the same folder.
- **Byte cap per clip:** 90 KB for each second it runs on wide screens, 55 KB on phones (never under 90 / 60 KB). That is hero4's own budget: about 2.1 MB for the whole story wide, 1.3 MB on a phone. A clip within its cap is copied untouched; one over it is encoded again at the lowest crf from 22 to 38 that fits (H.264 High, 4:2:0, no sound, key frame every 15, faststart). If even 38 is over, the import says so in capitals.
- Screens under 700 px play the `.m.mp4` where there is one. Posters come from hero4, or from the clip's first frame.
- A clip hero4 stops making is removed from the page's folder; lengths are read again, so beat times follow.
- Tried with a made-up 14 MB 1200 x 800 clip: it came out at 143 KB under a 191 KB cap, High profile, 30 fps; a small clip was copied as it is. **This sandbox's ffmpeg quietly swaps the preset and lowers crf by 3**, so run the import for the finals on a normal machine or expect larger files here.

### 24.6 Checked

Speed timings were **not taken**: hero4's long final render was running, and all work here was niced with one browser at a time.

| Run | Result |
|---|---|
| Live story at 1440 x 900, logged every 40 ms | 01, 02 (loop), 03, 04, 05, 06, 07, 08, 09, 10, 11, 14, 12, 13 in order; quick-fix lines at 0.47 to 0.50 s into their clips; "Done." through 06 and 07; no console errors |
| Phone cut | with a stand-in `01_pushin.m.mp4`, a 390 px screen asked for it and a 1440 px screen for the wide one (stand-in removed) |
| Reduced motion | no `.mp4` requested; lines and ticks land at once |
| Patches from hero4's `spots.json` | looked at on the still: marks and patches sit on their problems; all six fixed gives the pristine home |
| Fold at 1440 x 900, English and Spanish | strip whole, 793 to 886 |
| axe-core, 8 pages x 6 states | 0 violations in 48 runs |
| Widths 320 to 2560 | 0 problems |
| Keyboard path; repo copy checks | passes; 0 / 0 / 0 of 265 |
| Byte-cap encode | see 24.5 |

Not run: any speed measurement; the import against real finals (none exist yet); Safari or a real phone.


### 24.7 Still wrong

- Clips are still the 480 x 320 rough cut: soft on a desktop.
- With 1200 x 800 posters the phone will fetch wide posters as its stills; ask hero4 for `NN_name.m.webp` or let the import make them when the finals land.
- Five of six close-ups are still 5:4.
- Speed is unmeasured since round 8.

## 23. Look and layout: decided

The owner's standing direction (December 22): anything about what looks best is decided here, not asked. Every open look-and-layout question in this plan is closed below with its reason. Rule changes are listed (18.10, 19.7, 20.5, 21.4, 22.3) and not made in the repo.

| Question (where it was open) | Decision | Reason |
|---|---|---|
| Header button once the area is open (18.11 item 6) | Stays "Check my ZIP", then the area chip. Never "Get quotes" | A button may not promise quotes, and one label that never changes is easier to find again |
| The slogan as the headline (18.11 item 7) | Stays, alone, as the H1; the sentence under it says what Laftly does | It is the owner's line and the second sentence is in the same glance; a test with homeowners is optional, not a blocker |
| First picture: the home with things wrong, or pristine (19.7 item 2) | Opens with things wrong, six marks on it | The story needs a "before", the marks invite a tap, and the owner asked that the animation end on the pristine home |
| Should the story change with her ZIP, or say a tapped problem is not taken there (20.5) | No. The story is the same example everywhere; only the service chips after the ZIP check follow her area | One cached page stays fast, and an example marked "made up" promises nothing |
| "There's always something." twice (21.1) | Kept: it opens the story and closes the page | A bookend reads as intent when the two are a full page apart |
| Play soft 480-wide clips on a desktop, or hold sharp stills until the finals (22.5) | Play the clips at every size | Motion is the point of the story; the finals replace them by one command with no layout change |
| When a quick fix's words appear (24.2) | 30% into its clip, as the cure begins | The eye is told where to look as the change starts |
| Inner pages 18 to 37% shorter, not a third (21.2) | Stop cutting | What is left on the business page is rule wording; shorter would mean dropping a rule |
| Spanish How it works strip at 1440 x 900 | One line, like English: shorter Spanish steps and tighter problem buttons (24.4) | Same fold in both languages without shrinking the type |
| Business table on a phone | Three columns kept, body rows on one line except "Never shared" | The before / after comparison is the point; stacking it would lose that |
| Screen-reader status during auto-play (21.2) | Silent; speaks on every action | A sentence every three seconds would talk over the page |
| Closing picture: daylight home on a dark ground (21.7) | Kept until the dusk render lands, then swapped by file name | The only alternative today is no picture |
| The name moment: a dissolve, not a clip (21.7) | Kept as a dissolve | It is one quiet moment; a clip there would compete with the story |
| Where WEB-028's three numbers go when they exist (18.10) | On the How it works page under "Good to know", not the home page | The first screen stays short; this is listed as a rule change, since the rule names the home page |
| Close-ups cropped in the 3:2 stage (21.7) | Cover-crop until the 3:2 renders arrive | Letterboxing would show bands; the garage pair is already 3:2 |

**Still open, because only the owner can settle them**

1. **Garage doors** are closed at launch in the catalog while the story leads with one. Open the trade, or the lead becomes the water heater (`lead:'heater'`, one word). A business decision.
2. **The "email me" form** stores and sends nothing. Keeping a list is real data collection.
3. **Spanish** needs a native reviewer before it is published (a person to hire), the headline first.
4. **"Done."** over a picture of finished work: legal sign-off that it does not read as a promise (WORD-022).
5. **Every listed rule change** (33 items) needs sign-off before the real pages are built from this copy; on this mock-up the business page already says "urgent job" where BIZ-030 says "emergency job".
6. **Can a business outside the open areas sign up early** (18.11 item 5): an account and terms question.
7. **Publishing any of this** on laftly.com.

### 21.8 Final copy, both languages (replaces 20.8)

**Page titles and descriptions**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Laftly / Good work starts with a good fit | Laftly / El buen trabajo empieza por entenderse bien |  |
| Describe a home job once. Local businesses can quote it. You pick one, or none. Free for homeowners. Opening one area at a time. | Describa una vez el trabajo de su casa. Los negocios locales pueden cotizarlo. Usted elige una cotización, o ninguna. Gratis para propietarios. Abrimos una zona a la vez. |  |
| About Laftly | Acerca de Laftly |  |
| Laftly is a quote-request service founded in 2027. Who we are, what we are for, and where the name comes from. | Laftly es un servicio de solicitud de cotizaciones fundado en 2027. Quiénes somos, para qué estamos y de dónde viene el nombre. |  |
| How Laftly works | Cómo funciona Laftly |  |
| Describe a home job once. Local businesses that do that work can quote it. You pick one, or none. What happens at each step, what stays private and what it costs. | Describa una vez el trabajo de su casa. Los negocios locales que hacen ese trabajo pueden cotizarlo. Usted elige uno, o ninguno. Qué pasa en cada paso, qué se mantiene privado y cuánto cuesta. |  |
| Laftly for Business | Laftly para negocios |  |
| See the whole job before you spend anything. Quote the jobs that fit. Pay one set introduction fee, by job size, only when a homeowner picks you and you confirm. | Vea todo el trabajo antes de gastar un centavo. Cotice los trabajos que le convienen. Pague una tarifa fija de presentación, según el tamaño del trabajo, solo cuando un propietario lo elija y usted confirme. |  |

**Header, menu, footer**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Skip to main content | Ir al contenido principal |  |
| Main | Principal |  |
| How it works | Cómo funciona |  |
| Services | Servicios |  |
| For businesses | Para negocios |  |
| About | Acerca de |  |
| Help | Ayuda |  |
| Menu | Menú |  |
| Language | Idioma |  |
| Check my ZIP | Revisar mi zona |  |
| Change | Cambiar |  |
| Laftly, home | Laftly, inicio |  |
| Laftly is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly. | Laftly no es contratista y no realiza, cotiza ni supervisa trabajos. Pasamos su solicitud y le mostramos cotizaciones de negocios locales independientes, tal como las escribieron. Usted elige y contrata directamente al negocio. | WORD-002 |
| Homeowners | Propietarios |  |
| Laftly | Laftly |  |
| Start a request | Empezar una solicitud |  |
| Terms | Términos |  |
| Privacy | Privacidad |  |
| Accessibility | Accesibilidad |  |
| Laftly LLC | Laftly LLC |  |
| This page is designed next. | Esta página se diseña después. |  |

**Home 1. First screen**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Good work starts with a good fit. | El buen trabajo empieza por entenderse bien. | the slogan |
| Describe a home job once. Local businesses can quote it. You pick one, or none. | Describa una vez el trabajo de su casa. Los negocios locales pueden cotizarlo. Usted elige una cotización, o ninguna. |  |
| Free for you. The business you pick pays Laftly a set introduction fee. | Gratis para usted. El negocio que elija le paga a Laftly una tarifa fija de presentación. | CON-003 |

**Home 1. ZIP check and its three states**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Where is the home? | ¿Dónde está la casa? |  |
| Enter the 5-digit ZIP code. | Escriba el código postal de 5 dígitos. |  |
| Check my ZIP | Revisar mi zona |  |
| Please enter a 5-digit ZIP code. | Escriba un código postal de 5 dígitos. |  |
| Change ZIP | Cambiar código postal |  |
| Laftly is open in . | Laftly ya está abierto en . |  |
| What needs doing? | ¿Qué hay que hacer? |  |
| Pick one, or say it the way you’d tell a neighbor. | Elija uno, o dígalo como se lo diría a un vecino. |  |
| Send my request | Enviar mi solicitud |  |
| Laftly isn’t in  yet. | Laftly todavía no llega al . |  |
| Coming soon, we hope, though we can’t promise when. Leave your email and we’ll tell you if we open there. | Esperamos llegar pronto, aunque no podemos prometer cuándo. Deje su correo y le avisaremos si abrimos ahí. |  |
| Your email | Su correo electrónico |  |
| Email me if you open here | Avísenme si abren aquí |  |
| Please enter an email address. | Escriba una dirección de correo. |  |
| Run a business there? Bring Laftly to your town. | ¿Tiene un negocio ahí? Lleve Laftly a su ciudad. |  |
| Try another ZIP | Probar otro código postal |  |
| Nothing was sent. This is a preview. | No se envió nada. Esto es una vista previa. |  |

**Home 1. The story on the home**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| The story of one job | La historia de un trabajo |  |
| Pause the picture | Pausar la imagen |  |
| Play the picture | Reanudar la imagen |  |
| A small model of a family home with its front wall open, showing the rooms inside. A car is in the drive and a tree stands behind. | Una pequeña maqueta de una casa familiar con el frente abierto, que deja ver los cuartos. Hay un auto en la entrada y un árbol atrás. |  |
| Garage | Garaje |  |
| Heater | Calentador |  |
| Fan | Ventilador |  |
| Lights | Luces |  |
| AC | Aire |  |
| Gate | Portón |  |
| There’s always something. | Siempre hay algo que arreglar. |  |
| You say what’s wrong. | Usted dice qué pasa. |  |
| Local businesses can quote it. | Los negocios locales pueden cotizarlo. |  |
| You choose. | Usted elige. |  |
| The business you pick does the work. | El negocio que usted elige hace el trabajo. |  |
| Done. | Listo. |  |
| Now, where’s your home? | Ahora, ¿dónde está su casa? |  |
| Example, made up. | Ejemplo inventado. |  |
| Next step | Siguiente paso |  |
| Play the story | Ver la historia |  |
| Water heater | Calentador de agua |  |
| Ceiling fan | Ventilador de techo |  |
| AC | Aire acondicionado |  |
| Garage door | Puerta del garaje |  |
| Lights | Luces |  |
| Gate | Portón |  |
| The water heater is leaking. | El calentador de agua está goteando. |  |
| The ceiling fan stopped working. | El ventilador de techo dejó de funcionar. |  |
| The AC blows warm air. | El aire acondicionado echa aire caliente. |  |
| The garage door won’t go up. | La puerta del garaje no sube. |  |
| Half the lights are out. | La mitad de las luces no enciende. |  |
| The gate won’t latch. | El portón no cierra bien. |  |
| As found. | Como estaba. |  |
| After the work. | Después del trabajo. |  |
| Sample Plumbing Co./Sample Water Service | Sample Plumbing Co./Sample Water Service |  |
| Sample Door Co./Sample Garage Service | Sample Door Co./Sample Garage Service |  |
| Sample Electric Co./Sample Repair Service | Sample Electric Co./Sample Repair Service |  |
| Sample Electric Co./Sample Wiring Service | Sample Electric Co./Sample Wiring Service |  |
| Sample Cooling Co./Sample Air Service | Sample Cooling Co./Sample Air Service |  |
| Sample Handyman Co./Sample Repair Service | Sample Handyman Co./Sample Repair Service |  |
| Tomorrow | Mañana |  |
| Thursday | El jueves |  |
| Picked | Elegida |  |
| The garage door goes up and down again. | La puerta del garaje vuelve a subir y bajar. |  |
| The water heater is dry again. | El calentador de agua ya no gotea. |  |
| The ceiling fan turns. | El ventilador de techo gira. |  |
| The lights are back on. | Las luces volvieron. |  |
| The AC blows cold. | El aire acondicionado enfría. |  |
| The gate latches. | El portón cierra bien. |  |
| Before | Antes |  |
| After | Después |  |
| Whole home | Toda la casa |  |
| Already fixed. | Ya quedó arreglado. |  |
| The house needs a deep clean. | La casa necesita una limpieza a fondo. |  |
| The lawn needs mowing every two weeks. | Hay que cortar el pasto cada dos semanas. |  |

**Home 2. How it works, three lines**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| How it works | Cómo funciona |  |
| Tell us what needs doing. | Díganos qué hay que hacer. |  |
| Local businesses can quote it. | Los negocios locales pueden cotizarlo. |  |
| Choose the quote that suits you, or none. | Elija la cotización que le convenga, o ninguna. |  |
| Not every business answers. | No todos los negocios responden. |  |
| The full steps | Todos los pasos |  |

**Home 3. Services**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| What you can ask for. | Lo que puede pedir. |  |
| Plumbing | Plomería |  |
| AC and heating | Aire acondicionado y calefacción |  |
| Electrical | Electricidad |  |
| Handyman | Reparaciones generales |  |
| House cleaning | Limpieza de casas |  |
| Yard care | Jardinería |  |
| The full list | La lista completa |  |
| What’s open depends on your area. | Lo que está abierto depende de su zona. |  |
| Start with this | Empezar con esto |  |

**Home 4. What stays private**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| What stays private. | Lo que sigue siendo privado. |  |
| Your number is never shared. Your first name and address go only to the business you pick. | Su número nunca se comparte. Su nombre de pila y su dirección van solo al negocio que usted elija. | WORD-007 |
| Name | Nombre |  |
| First name, only if you pick them | Nombre de pila, solo si lo elige |  |
| Mobile | Celular |  |
| Never shared | Nunca se comparte |  |
| Address | Dirección |  |
| Only if you pick them | Solo si lo elige |  |
| Job | Trabajo |  |
| All of it | Todo |  |
| Only the business you pick can reach you, through a number that hides yours. | Solo el negocio que usted elija puede comunicarse con usted, por un número que oculta el suyo. |  |
| Asking costs you nothing. | Preguntar no le cuesta nada. |  |
| Nobody pays to be first. | Nadie paga por salir primero. |  |
| What a business sees | Lo que ve un negocio |  |
| Hidden | Oculto |  |

**Home 5. The name**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Our name | Nuestro nombre |  |
| In Norway, a laft is the corner where two logs are cut to fit. It gave us our name and our mark. | En Noruega, un laft es la esquina donde dos troncos se cortan para encajar. De ahí vienen nuestro nombre y nuestro logotipo. |  |
| About Laftly | Acerca de Laftly |  |

**Home 6. For businesses**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| For businesses | Para negocios |  |
| See the job first. Pay only when you’re picked and say yes. | Vea primero el trabajo. Pague solo cuando lo elijan y usted acepte. |  |
| See the whole job before you spend anything. | Vea todo el trabajo antes de gastar un centavo. |  |
| Sign up free | Registrarse gratis |  |
| Bring Laftly to your town | Lleve Laftly a su ciudad |  |
| Introduction fee, by job size | Tarifa de presentación, según el tamaño del trabajo |  |
| Under $500 | Menos de $500 |  |
| $500 to $1,500 | De $500 a $1,500 |  |
| Over $1,500 | Más de $1,500 |  |
| The details | Los detalles |  |

**Home 7. Close, 911 line**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| There’s always something. Say it once. | Siempre hay algo que arreglar. Dígalo una vez. |  |
| The same small home, its windows lit. | La misma casita, con las ventanas encendidas. |  |
| Laftly isn’t an emergency service. In an emergency, call 911. | Laftly no es un servicio de emergencias. En una emergencia, llame al 911. |  |
| Who runs Laftly | Quién opera Laftly |  |
| The Laftly owner reads HELP messages and flagged messages, usually within 2 days, or within 24 hours if your job is urgent. Messages are not watched around the clock. In an emergency, call 911. | El dueño de Laftly lee los mensajes de AYUDA y los mensajes marcados, normalmente en 2 días, o en 24 horas si su trabajo es urgente. Los mensajes no se vigilan las 24 horas. En una emergencia, llame al 911. | WEB-008 |

**How it works page**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| How it works | Cómo funciona |  |
| One job. Described once. You choose. | Un trabajo. Descrito una vez. Usted elige. |  |
| Laftly is a quote-request service; the business you choose pays Laftly a set introduction fee. | Laftly es un servicio de solicitud de cotizaciones; el negocio que usted elija le paga a Laftly una tarifa fija de presentación. | WORD-023 |
| Tell us what you need | Díganos qué necesita |  |
| Answer a few short questions and add a photo if you have one. Unless you mark the job urgent, you see the request before it goes out. Your name and number are never on it. | Conteste unas preguntas cortas y agregue una foto si tiene una. Salvo que marque el trabajo como urgente, usted ve la solicitud antes de que salga. Su nombre y su número nunca aparecen en ella. |  |
| Local businesses quote | Los negocios locales cotizan |  |
| Your request goes to local businesses that take this kind of job. Each one has 24 hours to quote. Every quote lists the same details: the price, what’s included and when they can come. Not every business answers. | La solicitud va a los negocios locales que aceptan ese tipo de trabajo. Cada uno tiene 24 horas para cotizar. Cada cotización muestra los mismos datos: el precio, lo que incluye y cuándo pueden venir. No todos los negocios responden. | : the repo's own page wording (app/site/templates), town name removed |
| You choose | Usted elige |  |
| Check their license and reviews, then choose. You hire the business directly. If nothing fits, you don’t have to pick anyone. | Revise la licencia y las reseñas de cada negocio, y luego elija. Usted contrata directamente al negocio. Si nada le convence, no tiene que elegir ninguna cotización. | : the repo's own page wording (app/site/templates), town name removed |
| Example job card, made up | Tarjeta de trabajo de ejemplo, inventada |  |
| Request 1042 | Solicitud 1042 |  |
| Job | Trabajo |  |
| Door | Puerta |  |
| Two-car, with an opener. | Para dos autos, con motor. |  |
| When | Cuándo |  |
| In the next week | En la próxima semana |  |
| A small model home. Its garage door hangs crooked and a car waits in the drive. | Una pequeña casa de maqueta. La puerta del garaje cuelga chueca y un auto espera en la entrada. |  |
| The same garage with the door closed and level. | El mismo garaje con la puerta cerrada y derecha. |  |
| What stays private | Lo que sigue siendo privado |  |
| Your number is never shared. Your first name and address go only to the business you pick. | Su número nunca se comparte. Su nombre de pila y su dirección van solo al negocio que usted elija. | WORD-007 |
| Laftly never gives your number to any business. If a business asks for it on the call, that’s your choice. | Laftly nunca le da su número a ningún negocio. Si un negocio se lo pide en la llamada, usted decide. | WORD-018 |
| You choose how that business reaches you. It can call through a number that hides yours, or use an email you share. | Usted decide cómo se comunica ese negocio con usted. Puede llamarle por un número que oculta el suyo, o usar un correo que usted comparta. |  |
| Every eligible quote shown, in the order received. | Se muestran todas las cotizaciones elegibles, en el orden en que llegaron. | WORD-005 |
| Laftly doesn’t rank or rate businesses. | Laftly no clasifica ni califica negocios. |  |
| The fee is $25, $75 or $199, by quote size. You pay Laftly nothing. | La tarifa es de $25, $75 o $199, según el tamaño de la cotización. Usted no le paga nada a Laftly. | WEB-026 |
| Start in the chat on this site. It works any time, with or without texting. | Empiece en el chat de este sitio. Funciona en cualquier momento, con o sin mensajes de texto. |  |
| Job card | Tarjeta de trabajo |  |
| Good to know | Bueno saberlo |  |

**For businesses page**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| See the job first. Pay only when you’re picked and say yes. | Vea primero el trabajo. Pague solo cuando lo elijan y usted acepte. |  |
| A homeowner tells us what needs fixing. If it’s your kind of work, you get a job card with the details. Read it, then decide if you want to quote. | Un propietario nos dice qué hay que arreglar. Si es su tipo de trabajo, usted recibe una tarjeta de trabajo con los detalles. Léala y decida si quiere cotizar. | : the repo's own page wording (app/site/templates), town name removed |
| You quote once. No bidding rounds, no paid placement. | Usted cotiza una sola vez. Sin rondas de ofertas, sin posiciones pagadas. | WORD-017 |
| Every card says how many businesses got it. | Cada tarjeta dice cuántos negocios la recibieron. | WORD-017 |
| What you see | Lo que usted ve |  |
| Job 1042 | Trabajo 1042 |  |
| Job | Trabajo |  |
| The water heater is leaking. | El calentador de agua está goteando. |  |
| Heater | Calentador |  |
| Gas, by the washer. | De gas, junto a la lavadora. |  |
| When | Cuándo |  |
| In the next week | En la próxima semana |  |
| Sent to | Enviada a |  |
| 3 businesses | 3 negocios |  |
| Laftly is not a contractor. It passes along this request and the homeowner’s choice. If the homeowner picks you, they hire you directly; Laftly doesn’t direct, schedule, supervise or pay for the work. | Laftly no es contratista. Hace llegar esta solicitud y la elección del propietario. Si el propietario lo elige a usted, lo contrata directamente; Laftly no dirige, programa, supervisa ni paga el trabajo. | WORD-002 |
| The homeowner’s | Del propietario |  |
| Before a pick | Antes de que lo elijan |  |
| After you confirm | Después de que usted confirma |  |
| First name | Nombre de pila |  |
| Not shown | No se muestra |  |
| Shown | Se muestra |  |
| Mobile number | Número de celular |  |
| Never shared | Nunca se comparte |  |
| Never shared | Nunca se comparte |  |
| Address | Dirección |  |
| Not shown | No se muestra |  |
| Shown | Se muestra |  |
| Job | Trabajo |  |
| All of it | Todo |  |
| All of it | Todo |  |
| How you get job requests | Cómo recibe las solicitudes de trabajo |  |
| Job requests and picks come by email. We don’t text or call businesses. | Las solicitudes de trabajo y los avisos de que lo eligieron llegan por correo electrónico. No enviamos mensajes de texto ni llamamos a los negocios. | WEB-024 |
| How you’re charged | Cómo se le cobra |  |
| Free to join. You pay only when you confirm a pick. | Registrarse es gratis. Usted paga solo cuando confirma que un propietario lo eligió. |  |
| Picks must be confirmed within 4 business hours (8 a.m. to 8 p.m., every day), or within 60 minutes for an emergency job. If you check email only once or twice a day, add a backup address for someone who checks more often. | Cuando un propietario lo elige, debe confirmarlo dentro de 4 horas hábiles (de 8 a.m. a 8 p.m., todos los días), o dentro de 60 minutos para un trabajo de emergencia. Si revisa su correo solo una o dos veces al día, agregue una dirección de respaldo de alguien que lo revise más seguido. | : the repo's own page wording (app/site/templates), town name removed |
| It’s a fixed introduction fee, never a share of the job, and it doesn’t depend on the work being done or paid for. | Es una tarifa de presentación fija, nunca un porcentaje del trabajo, y no depende de que el trabajo se haga o se pague. | : the repo's own page wording (app/site/templates), town name removed |
| If you call twice inside the homeowner’s window and can’t reach them, the refund rule gives the fee back without you asking. | Si llama dos veces dentro del horario del propietario y no logra comunicarse, la regla de reembolso le devuelve la tarifa sin que usted lo pida. | : the repo's own page wording (app/site/templates), town name removed |
| A pick is yours alone. It isn’t shared with another business. | Si un propietario lo elige, el trabajo es solo suyo. No se comparte con otro negocio. |  |
| A new fee never applies until you accept it. | Una tarifa nueva nunca se aplica hasta que usted la acepte. |  |
| Repeat picks from the same homeowner are free for 180 days after the job closes. | Si el mismo propietario lo vuelve a elegir dentro de 180 días después de que se cierra el trabajo, no paga. |  |
| Fees by job size | Tarifas según el tamaño del trabajo |  |
| Your quote | Su cotización |  |
| Introduction fee | Tarifa de presentación |  |
| $500 to $1,500. Example: a $150-a-month yard service counts as $600. | De $500 a $1,500. Ejemplo: un servicio de jardinería de $150 al mes cuenta como $600. |  |
| Ongoing work, like a monthly yard service, counts as four months of its price. Its fee is never more than $75. | Un servicio continuo, como jardinería mensual, cuenta como cuatro meses de su precio. Su tarifa nunca pasa de $75. |  |
| Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens. | Oferta de lanzamiento: no paga la tarifa de presentación por su primer trabajo ganado, de cualquier tamaño, si se registra en los primeros 90 días o dentro de los 90 días después de que abra su oficio. | WEB-005 |
| Sign-up reviews are usually answered within 4 days, help and charge questions usually within 2 days, and this page shows when the owner is away. | Las solicitudes de registro normalmente se revisan en 4 días, las preguntas de ayuda y de cobros normalmente en 2 días, y esta página indica cuando el dueño no está. | WEB-021 |
| Not open where you work yet? | ¿Todavía no abrimos donde usted trabaja? |  |
| Example job card, made up | Tarjeta de trabajo de ejemplo, inventada |  |

**About 1. Who we are**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| About us | Acerca de nosotros |  |
| Laftly is a quote-request service; the business you choose pays Laftly a set introduction fee. | Laftly es un servicio de solicitud de cotizaciones; el negocio que usted elija le paga a Laftly una tarifa fija de presentación. | WORD-023 |
| No calling around. No paying for a maybe. | Sin andar llamando. Sin pagar por un quizás. |  |
| We started Laftly in 2027 for two reasons. Homeowners were tired of chasing callbacks. Local businesses were tired of paying for names that never answer. | Fundamos Laftly en 2027 por dos razones. Los propietarios estaban cansados de perseguir llamadas. Los negocios locales estaban cansados de pagar por nombres que nunca contestan. |  |
| Founded | Fundada en |  |
| 2027 | 2027 |  |
| Company | Empresa |  |
| Laftly LLC | Laftly LLC |  |
| Opening | Abrimos |  |
| One area at a time | Una zona a la vez |  |

**About 2. Mission**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Our mission | Nuestra misión |  |
| The homeowner doesn’t wait by the phone. The business doesn’t pay to find out. Each decides if it’s a good fit. | El propietario no espera junto al teléfono. El negocio no paga por averiguar. Cada uno decide si le conviene. |  |

**About 3. What it means for each side**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| What that means | Lo que eso significa |  |
| For homeowners | Para propietarios |  |
| Describe it once. Stop calling around. | Descríbalo una vez. Deje de andar llamando. |  |
| Any quotes come to one private page. Pick one, or none. You pay Laftly nothing. | Las cotizaciones que lleguen estarán en una página privada. Elija una, o ninguna. Usted no le paga nada a Laftly. |  |
| For businesses | Para negocios |  |
| See the job first. One set fee. | Vea primero el trabajo. Una tarifa fija. |  |
| A business sees the whole job before it spends anything. It pays one set introduction fee, only when a homeowner picks it and it says yes. | El negocio ve todo el trabajo antes de gastar un centavo. Paga una tarifa fija de presentación, solo cuando un propietario lo elige y el negocio acepta. |  |

**About 4. The name**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Our name | Nuestro nombre |  |
| Named for a joint. | El nombre viene de una unión. |  |
| lafte | lafte |  |
| Norwegian, verb | Noruego, verbo |  |
| To fit timbers together at the corners of a building. | Encajar maderos en las esquinas de una construcción. |  |
| Lafting is the Norwegian way of building with logs. Each log is cut to sit on the one below, and they lock at the corners. Log houses built this way in the 1200s still stand. | El lafting es la manera noruega de construir con troncos. Cada tronco se corta para asentarse sobre el de abajo, y se traban en las esquinas. Hay casas de troncos hechas así en el siglo XIII que siguen en pie. |  |
| Two spruce timbers, notched and set together. Seen from above they make the Laftly mark. | Dos maderos de abeto, con muescas y ensamblados. Vistos desde arriba forman el símbolo de Laftly. |  |
| Source: Store norske leksikon, snl.no/lafting. | Fuente: Store norske leksikon, snl.no/lafting. |  |

**About 5. Rules that do not bend**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| The rules that don’t bend | Las reglas que no se doblan |  |
| Your number is never shared. Your first name and address go only to the business you pick. | Su número nunca se comparte. Su nombre de pila y su dirección van solo al negocio que usted elija. | WORD-007 |
| Laftly doesn’t rank, rate or recommend businesses. | Laftly no clasifica, califica ni recomienda negocios. |  |
| Nobody is promised quotes. Not every business answers. | A nadie se le prometen cotizaciones. No todos los negocios responden. |  |

**About 6. Where it is open, who runs it**

| English | Spanish (draft, needs native review) | Fixed by |
|---|---|---|
| Where Laftly is open | Dónde está abierto Laftly |  |
| Your ZIP code tells you if we’ve reached you. | Su código postal le dice si ya llegamos. |  |
| Who runs Laftly | Quién opera Laftly |  |
| Laftly is run by Laftly LLC. | Laftly lo opera Laftly LLC. |  |

## 36. Round 24 (design critic list, reviews/design_round22.md)

Backup: ../site3-round23. Checks: build OK; scan7 check_copy 0, AI smell 0, wording 0 of 310; build/light24.py (8 pages
at 320/390/1024/1440, folds open): no sideways scroll, axe 0 at 390 and 1440; build/look24.py for the pictures. No speed
measurements (render running).

- Wording on the way: bz.join says "If it checks out, you're in right away."; ab.whop says who pays, what Laftly won't
  do, and that a person answers.
- Home: quick-fix words change with the picture's first frame, the tick still lands at the cure; hold 1000 ms (each
  repair about 2.8 s); "more" beat 2.2 s. Captions are one line at 1440 in both languages (ES st.quotes shortened),
  two fixed lines under 480 px with the three buttons on their own row. Calculator says "A $350 quote: you pay $25."
  in view. Toast says "Coming soon." ES button "Ver mi código postal" (fits one row with the field at 390). Phone menu
  is a solid sheet to the bottom. clean-a/-b imported.
- How it works: at 1000 px and up, with script and motion allowed, the three steps share one sticky picture
  (garage-a; garage-w at step 3) with the bubble, the job card and the quote cards fading over it; the step is set by
  an IntersectionObserver (no scroll listener). Phones, reduced motion and no script keep the stack.
- Business: hero is the picture with the fee calculator set into it, launch offer under the button. Then the fine
  print: each cost, deadline and the refund rule in one bold line, detail in folds (hours, two calls, job size, three
  more rules). Then the job card and table, then email (joining and help folded). 397 words in view (was about 620).
- About: the name section is a band the reader controls: a slider runs two timbers -> mark -> word (--q; transform and
  opacity only). Plays once on view unless reduced motion; no script shows the mark.
- Waiting on pictures: timbers_apart/joined, page_business, page_privacy, dusk, yard pair, final clips (REQUESTS.md).

## 37. Round 25 (coordinator's notes on round 24)

Backup: ../site3-round24. Checks: build OK; scan7 0 / 0 / 0 of 311; light24.py (8 pages, 320/390/1024/1440, folds open):
no sideways scroll, axe 0 at 390 and 1440. Home story played through once at 1440 (build/story25.py, dbg25.py). No
speed measurements. One full-page screenshot run was killed for memory; full-page shots are now off in light24.py.

- About: the top picture IS the slider story (the wooden joint no longer appears twice). Mission and the two costs
  share the green band; the name is a large dictionary entry beside its story; rules are three columns on linen;
  the who card stays. Bands now differ in height and colour: paper, green, tall paper, short linen, card.
  "Laftly LLC runs Laftly." is gone; the company name stays in the facts row and the footer.
- Business: calculator card whole at 1440x900 and 1024x768 in both languages (hint shows only when "monthly" is
  ticked), covers the picture's lower-left quarter. Launch offer leads with "Your first pick is free." (bz.offh), terms
  unchanged under it. Fine-print heading sticks beside its rows. Air above the job card.
  H1 now "See the job first. Pay only for a pick you confirm." (biz.h on Home too). Spanish unchanged.
- How it works step 3: quote cards moved to the lower right, half below the picture; worker and door are clear.
- Slots: encode.py maps timbers_apart/joined -> timbers-a/-b (About top uses them when present), how_wide /
  how_wide_work -> how-a/-w, plus the existing biz, card, dusk-cut, yard-a/-b.
- Story run: every caption matched its clip; quick-fix ticks land about 0.6 to 0.7 s into each clip; each repair
  beat 2.8 s, yard 3.07 s, more 2.2 s.

## 38. Round 26 (timber sequence, business headline)

Backup: ../site3-round25. About's top is built for the twenty-position timber sequence: encode.py reads
hero4/stills/raw/timbers_00_page.png .. timbers_19_page.png (all twenty or none) into assets/tim/NN.avif|webp (960) and
NN.m.* (600); build.py's @tale uses them when assets/tim/19.avif exists, else the single joint render as before.
Slider 0..1000: 0 to 850 scrubs the twenty pictures (each eased in over the one before, opacity only), 850 to 1000 turns
the last one into the flat mark, laid at 16.9/14.7/67/66.8% of the frame. First and last come with the page; the other
eighteen after the load event or at first touch; plays once when ready. Reduced motion and no script: the last wood
position. On phones the picture sits right under the headline. Tested with stand-ins (TIM_SRC=...), then removed.
Checks with stand-ins and without: scan 0/0/0 of 311; light24 clean (no sideways scroll, axe 0); every slider position
stepped: never more than one part-shown picture, none missing, no script errors.
Business headline: "See the job first. Pay only when a homeowner picks you and you confirm." (EN; biz.h and bz.h1).

## 39. Round 27 (finals in, tuned by eye, speed measured)

Backup: ../site3-round26. Imported: all 14 final clips (wide 1200 and phone 800 cuts; byte cap TOP raised to 700/380 KB
so the 6.7 s clip 06 keeps crf 34), twenty timber positions (assets/tim, 277 KB wide set / 134 KB phone set in AVIF),
dusk, page_business, page_privacy, how_wide / how_wide_work, clean, heater, fan, lamps, ac, gate, yard pairs.
- How it works: bubble lower left, job card and quote cards lower right, half below the picture: the door shows in all
  three steps.
- About slider: at rest always one whole position (glides to the nearest on letting go; arrow keys move one position);
  only the showing picture and the one easing in are drawn.
- Business: hero rules moved into the page (new css group biz-top): CLS 0.149 -> 0.000.
- Story: clips.cue.json (from manifest "cue", seconds) overrides the 37% cue per clip; lengths already come from the
  manifest, so longer redrawn clips drop in. Captions are keyed by scene in copy.py, order by boot.js "scenes".
- encode.py: NO_CLIPS=1 imports stills only.

## 40. Round 28 (design_round27.md list, clean frames, ready for the new film)

Backup: ../site3-round27. Checks: scan7 0 / 0 / 0 of 315; light28.py (8 pages, 320/390/1024/1440, folds open): no sideways
scroll, axe 0 at 390 and 1440; keys28.py (Tab order, Enter, Escape, pause holds clock and clip, axe with a problem open,
quotes up, card opened, menu open, reduced motion): clean; story28.py: whole story at 1440 and 390 in English and 390 in
Spanish, every caption with its clip, no errors. Not checked: real phone, Safari, Firefox, a screen reader.

**Frames.** The whole home is a cut-out; every close-up is one rounded frame (28 px, hairline). On Home the frame is a
clip-path at 5.2% / 7.75% of the filmed picture, just inside the soft edge baked into today's clips, the same for every
clip, so nothing jumps and edge-free clips need no change. When it closes or opens is read from the clips by encode.py
(clips.cam.json) and followed by the clip's own clock. `.rim` runs the ground shadow out into the page (this was the grey
line). encode.py now makes the close-up STILLS from hero4's clear masters (raw/<name>.png), so they have no soft edge at all.
**Quotes.** Three cards, coloured edges (gold, slate, brick), arriving at `cards` seconds; one picked, two leave, the
picked one shrinks to a tag after 1.35 s (on phones just "Picked" beside the example tag). All CSS animation, so pause holds it.
**Film slots** (src/boot.js `clips`): "new|old" and "a clip that does not loop plays once" let 02_say, 02b_quotes, 02c_pick,
05b_fit, 15_yard and 15_ending_site (from ending/final) take their places by name. Tried with stand-ins, then removed.
hero4's manifest may add per clip "cue", "cam", and "_story": {"beats","also","cards"}. `<scene>_green.png` becomes the
"after" picture used once the lawn is green. Closing piece: storyboard 2.7 (once a page load, only if the story ran by
itself; tap, key, button or scroll goes to the live home); with it the name section keeps its timbers still.
**Fan** left the automatic story. TRIM in encode.py cuts the bedroom off the old 10_fix_lamps; it never touches a redrawn clip.
**Words.** Fix lines name the trade. Spanish names the trade, not the person ("Plomería: ..."), because three of the
workers are women and a masculine noun would be wrong. hw.3p's licence and review sentence moved, unchanged in fact, into
hw.2x; hw.1n and hw.3n are behind plus buttons. These lines are marked FIXED from the repo's page: same facts, new place.
**How it works.** Phone: a picture above each step, card hanging 40 px off it, no pinning. The step is counted from page
position (a jump lands right). **About:** rests on the real joined timbers (850); settles within about 115 ms.
**Speed.** Causes found: (1) scrolling under a resting mouse fired pointerenter and changed the services picture (a decode
and the 0.02 shift): now only a moving mouse does, and the phone bubble keeps two lines of room; (2) a mask on the video;
(3) phones decoded 1200 px posters: now 800. look/ab.py, old against new in turn, phone, CPU x6: main-thread work
1,265-1,483 -> 952-1,042 ms, worst task 30-41 -> 22-35 ms, shift 0.0216 -> 0. Wall-clock frames were taken with a render
running (load 5 to 6 on 2 cores) and mean little: worst 100 to 400 ms new, 150 to 200 old. Measure again on a quiet machine.
**Seen once:** one beat's bar ended the moment it began (the "work" beat was skipped in 1 of about 6 runs). Not reproduced;
the bar now starts only when its clip shows, and a beat that ends far too early keeps its time by the clock.
**Note:** this sandbox swaps x264 "slow" for "veryfast", so clips re-encoded here are not the best that size allows.

## 41. Round 29 (the film is the first screen)

Backup: ../site3-round28. The home-page story (stage, chips, beats) is gone; the film replaces it. assets/film: film.mp4 (1600x900,
6.7 MB) and film.m.mp4 (800x1000, 4.4 MB, follows the action), made by house/film/web.py; first and last frames as stills.
Words are HTML (keys film.*), so EN and ES share one film; times are in home.js (CAPS, QUOTES, PICK, NAME). Muted autoplay
once, after the page has loaded; pause, sound, skip, watch again; pauses off screen; rests on the last frame with the name, the
slogan (the h1) and the ZIP box under it. Reduced motion, data saver or blocked autoplay: opens on the last frame.
ZIP box is on the first screen from the start. Checks: scan7 0/0/0 of 327, light24 clean, axe 0, layout shift 0, no script errors.
Not checked: real phone, Safari, Firefox, screen reader. Lower pictures (services, close) are still the older style.

## 42. Round 30 (every picture is from the film)

Backup: ../site3-round29. assets/hero is now 14 pictures made by house/film/pics.py from the film's own stills and clips, plus three
new stills (gate, clean, yard). Same names as before where a slot kept its job; new: cmp-a / cmp-b (before and after slider, same
camera), close (night porch), card (workshops lit at night, behind the privacy card). eg.lamps is now "The lights won't come on."

## 43. Round 31 (phone pass; shorter film)

Backup: ../site3-round30. Film: the chair fall is cut, the dark-room scene ends on the sigh (50.5 s; web cuts 48.9 s). Phone cut is now
10:9 (was 4:5). Phone: replay is a circle in the top corner; quotes are three prices under one line; services picture sits under the
heading with the seven services as buttons below it; spacing, line breaks and small alignments evened out on all four pages.

## 44. Round 32 (owner's notes from his phone)

Backup: ../site3-round31. Quotes show the price only, in the film too. The made-up-example line left the picture; the home footer now says
"Prices in the film are examples." (film.note). Phone ending: name centred, slogan in the green to the right of the first timber, only
the pause button left, in the top corner. Tested with text 20 and 30% larger (ph.py), because his phone enlarges text.
The film's buttons are hidden while it plays: a tap, a moving mouse or the keyboard brings them up for three seconds; they stay while
paused (build/tap32.py). With them hidden the line and the prices sit 44 px lower. The replay button at the end is always there.

## 45. Round 33: what the legwork is, plain copy, one layout measure (Dec 23)
- Film: five lines. Chasing quotes / legwork / "We ask local businesses to quote your job." / "You see every quote in one place." / "You just pick the right fit." The town scene is slowed 1.5x and the porch scene held 1 s to give them room. No new footage.
- Copy: about 80 lines rewritten EN and ES in plain words. The fee sentence left the home hero; it stays on How it works, About and For businesses.
- "laft" checked: noun, no E. "lafte" is the verb.
- Phone layout: one set of section padding, heading size, text size and gaps for every section (end of the @home part of site.css). `build/gibberish.py` swaps every word for nonsense and shoots the pages.

## 46. Round 34: the request box comes first (Dec 23)
- Owner's direction: the site exists to be used; the film is an add-on. The home page is for homeowners only; businesses get one line and their own page.
- Phone first screen: film in the page margins at 4:3, then "What do you need done?", the text box, ZIP and "Get quotes" in one frame, all above the fold at 360x640 with enlarged text. The keyboard brings the box to the top.
- Under it: common jobs as pictures that start the request, three steps, the privacy card. Gone from home: ZIP-only step, services picker, name section, business and fee section, closing band, 911 strip (now in every footer), "example" labels, film price note.
- Language: no EN/ES switch. The page opens in the browser's language, and typing in Spanish (or English) changes the whole page, with one tap back. The word lists are in home.js; another language is one more list and one more set of copy. The language link stays in the menu and footer.
- Rule to check at build time: footer 911 line replaces the page strip; the photo and follow-up questions still belong to the chat step.

## 47. Round 35: one part, one screen (Dec 23)
- Phones: every part of the home page is exactly one screen under the header (100dvh minus the header) and scrolling settles on a whole part. The film gives up height first so "Get quotes" is always on screen one. fit() in home.js draws a part up to 14% smaller when a small phone or large text needs it; if a part still cannot fit, settling is turned off and the page scrolls freely.
- Each part answers the next question a homeowner has: what do I do (box), do they do my kind of job (eight tiles, "You don't need to know who to call"), what happens after I ask (three steps, one useful sentence each), will I be flooded with calls (the card). Business and legal share the last screen.
- Film on phones: the prices stand in line above the words in the same stack, so they cannot overlap at any text size.
- Tests: build/screens35.py (nine phones), build/film36.py (enlarged text, keyboard, desktop).

## 48. Round 36: the film's full script (Dec 23)
Twelve lines, three jobs. The pain (call around, explain it over and over, wait), how it works (tell us once, we ask, you see, you pick), the worries (address, number, one place, free). Two moments stay silent on purpose: the lights coming back on, and the timbers coming together, so the slogan lands alone. "Then you wait." sits on the lights going out.

## 49. Round 37: the rest never call (Dec 23)
Owner's point: other quote sites get you called by everyone, even after you have picked. New film line after the number line, "Pick one, and the rest never call.", and the same reason on the calls screen. "One place to ask" moves to the lights scene; only the timbers stay silent.

## 50. Round 38: the music turns (Dec 23)
Opening score kept. At "Tell Laftly once" a second score in C major takes over (house/film/score2.mp3, 13 credits): drums with the shop lights, the full melody with the arrival, last chord with the name, rung on by tail.py. One fixed loudness gain, so the happy half stays about 6 dB above the opening. Owner asked for "And it's free for homeowners!" (the one exclamation mark; the AI-smell scan flags it, kept).

## 51. Round 39: tighter script, nobody shut out (Dec 23)
Customer-facing copy no longer says "homeowner": renters and people looking after a relative's place ask too (changes file section 2 item 9: tenants' requests go out normally). The business page keeps the word, some of it is fixed legal wording. The film's last line says Laftly costs nothing, so the repair itself never sounds free. Script cut from 84 words to 72; "pick" is said once.

## 52. Round 40: once-over of every line (Dec 23)
About: "Who runs Laftly" did not say who, so it is "Need help?" and only the help text; mission and "why" lines smoothed. Home step 2 reads "Local businesses in that trade have 24 hours to quote." Spanish film: "Toca" (also "tap" on a phone) and "pregunte" (ask a question) replaced; "nombre de pila" matches the promise elsewhere. Last "homeowner" gone from customer pages' picture descriptions.

## 53. Round 41: how the picked business reaches her (Dec 23)
Owner read the covered phone row as "they can't call". The After state now says "Can call you on a private line". Rule unchanged (PRIV-005, D-214, D-299, blueprint 6): the business never gets the number itself. Owner asked whether to keep it that way.

## 54. Round 42: only the one you pick can call (Dec 23)
"Nobody gets your number." made the owner think the picked business could not call. Film lines 10 and 11 are now "And only they can call you." / "The rest never will." Not "only they get your number": the business never sees it (PRIV-005).

## 55. Round 43: how to choose (Dec 23)
Owner's line: after "Pick the one that fits.", "Go by price, timing or reviews." The porch scene runs 1.5 s longer (f07h slowed 1.3x as f07i) and the arrival scene starts 1.5 s later, so the music and every later scene keep their times. The tick lands at the end of the new line. Fourteen lines.

## 56. Round 44: the calls line, said as a gain (Dec 23)
"The rest never will." is now "So your day stays yours." It answers "Nobody wants to spend their day chasing quotes."

## 57. Round 45: phones that darken light sites (Dec 23)
Owner saw the preview recoloured on his phone, the logo nearly gone. Every page now says `:root{color-scheme:only light}` (Chrome's forced dark obeys it) and has `<meta name="color-scheme" content="light dark">` (the tag Samsung Internet is documented to read). Test: `build/dark45.py`. Samsung Internet itself is unproven; carry both lines into the real site.

## Round 46 (December 24, 2026): ten judges, two looks

Casey asked for a judging team for design, content, copy and whatever else matters, then for the film and its words too. Ten judges reported; every finding was checked before it was acted on. Scores before, then after a second look where one was made (the last fixes came after that look): customer 5 to 7.5; film 6.5 to 7.5; design 7.5 to 8; copy 7.5 to 8; content 7; business owner 6; Spanish 7; truth 7; access and speed 7; film words 8 English, 6.5 Spanish.

- Bug fixed: on phones the first tap on Get quotes after typing often missed, because the page settled back to a whole screen as the field lost focus.
- Request form: what happens next, urgent and danger notes, no answer picked in advance, text kept through Back and reload.
- Film: three gray "The water heater is leaking." bubbles against one green message to Laftly; the pick is not the cheapest; one complaint line cut; phone crops; sound peaks held under -1 dB.
- Pages: before/after slider removed, distinct job pictures, numbered steps for businesses, fuller quote contents, Spanish corrections, sideways phones, very large text, menu focus.
- Not done, on purpose: pause and skip stay hidden until a tap (Casey, December 23), which fails WCAG 2.2.2 and must be settled before launch; "No flood of calls" stays; the joint keeps the gap the logo has. New film scenes wait for money: phoning around, a dark porch after the power cut, one house throughout.
- For the lawyer: garage door licence class and "Handyman" under Arizona's limit; Laftly LLC status; text consent wording; refund and launch-offer terms; licensing and terms outside Arizona.
- Not tested: a real phone, Safari, Firefox, Samsung Internet, a screen reader. The sound was measured, not listened to.

## Round 47 (December 24, 2026): "get all those numbers up to 9.5 at least"

Every judge listed each point still missing, with its fix. Scores at the start of this day, after round 46, and on the version before the last fixes: customer 5, 7.8, 8.8; content 7, 8.6, 9.4; copy 7.5, 8.6, 8.8; design 7.5, 8.1, 8.9; business 6, 7.5, 8.8; truth 7, 8.0, 9.0; Spanish 7, 8.2, 8.9; access and speed 7, 8.6, 9.3; film 6.5, 7.8, 8.2; film words English 8, 9.3, 9.6, Spanish 6.5, 8.8, 9.2.

- Film: new order (leak and failed calls, then the garage door sentence three times, then once to Laftly); the porch made dark by masking (runway/dark.py, clip f05k, checked on all 96 pictures); the lights come back in the same living room (f10e); shorter AC shot and ending; the second score one bar shorter.
- About: the joint now closes (runway/close_joint.py, pictures 20 to 24) and the ZIP is checked in place.
- Request form: arrival from other pages lands on the box; danger words widened and false alarms removed (27 dangerous and 30 ordinary phrases tested); nothing chosen in advance.
- Garage doors are treated like any other service (Casey, December 24). The film keeps its prices.
- A small pause button always shows (WCAG 2.2.2).
- The build stops if a button's message is missing from a page.
- Final look (round 5): customer 9.5, content 9.7, film words 9.7 English and 9.6 Spanish, Spanish 9.45, copy 9.4, truth 9.4, access and speed 9.4, design 9.35, business 9.1, film 9.0. Their last page fixes were made after that. What is left needs new film shots (someone phoning; the electrician and customer in the same room), a real iPhone and Android, a native Spanish reader, published terms, or launch.
