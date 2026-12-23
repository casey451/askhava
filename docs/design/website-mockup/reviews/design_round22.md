# Design review, round 22

Reviewed: `/tmp/claude-0/s/471770139541/scratchpad/site3-round22` (frozen copy, read-only), December 23, 2026.

## What was run

- One browser at low priority on my own server (port 8801, now stopped). No speed measurements. No files in the site changed.
- 1440x900 and 390x844 (touch): the whole home story with the caption logged at each sample (22 samples at 1440, 11 at 390), three problems tapped plus Before/After, ZIPs 12 / 60601 / 86403, the service picker, two rows of the services list, a "coming soon" link, the phone menu, 24 Tab stops, internal links.
- All four English pages scrolled at both widths. Spanish: home and Business, top to bottom at 390 and 1440, looked at quickly.
- Final pictures judged from `hero4/stills/raw` (16 stills) and one mid frame each of four clips in `hero4/frames_story`. Softness in the built clips was not marked down.
- Not run: real phone, Safari, Firefox, screen reader, reduced-motion mode this round.
- Screenshots: `/tmp/claude-0/s/471770139541/scratchpad/critic6/` (sh_s1440.jpg story, sh_i1440.jpg, sh_p1440.jpg, sh_m1.jpg to sh_m3.jpg, sh_final.jpg final pictures).

## Scores

Juror scale. Site of the Day is about 7.5; the last two Sites of the Year scored about 8.2.

| Page | Now | Expected with final pictures | Can it reach 10? |
|---|---|---|---|
| Home | 8.6 | 9.0 | Yes, with must-do 1 to 6 |
| How it works | 7.8 | 8.2 | Yes, but only with item 7 (its own staged moment) |
| For businesses | 7.6 | 8.0 | Not as it is built; see below |
| About | 7.6 | 7.8 | Not without a picture story of its own (item 9) |
| Spanish (quick pass) | about 0.3 under English | same | Yes, after item 12 |

The expected column is a forecast, not a measurement.

Why Business cannot reach 10 as built: it is 519 words of fee rules in even columns (641 in Spanish). A juror scores a rules page as a rules page. It reaches 9 with items 8 and 10, and 10 only if the fee rules move behind "More fee rules" and the page is led by the calculator and one picture story.

## Home, by criterion

| Criterion | Score | Reason |
|---|---|---|
| First five seconds | 9 | Slogan, ZIP box, the cutaway home and three steps all in one screen; the story starts at 1 s |
| Composition | 8.5 | Strong first screen; a 400 px empty band beside the privacy card at 1440 |
| Type | 9 | Consistent serif with italic accents; nothing under 17 px |
| Spacing | 8 | Tight at the top, loose around the timber mark and privacy section |
| Colour | 9 | Ivory, evergreen, warm wood; the dry-lawn problem is now a deliberate seventh repair |
| Pictures and words | 8.5 | Each caption names what the picture shows; two captions wrap under the picture |
| Interactions | 8.5 | ZIP, service picker, Before / After / Whole home, fee calculator all work |
| Motion design | 8 | Beats are clear; the five-repair tour is still quick |
| Detail | 8 | Picked tag, covered lines on the privacy card; a few loose ends below |
| Phone | 8 | Home and box in one screen; chips cut off, long captions wrap |
| Memorability | 9 | The repair story on one model home is the thing people will describe |

## Already excellent: do not touch

- The first screen at 1440: slogan, ZIP card, home, caption, three steps.
- The story order and its captions: "There's always something." through "Your turn. Where's the job?"
- "Picked" on the chosen quote, and the losing quote leaving.
- The ZIP check and both answers, and the town staying in the header on every page.
- The service picker writing a plain sentence without overwriting typed words.
- The privacy card with covered lines and the Before you pick / After the business confirms switch.
- The typeface pairing, the palette, the 17 px floor.
- The final stills: garage, heater with puddle then dry, gate, lights, and the sprinkler finale.
- No "Illustration" labels anywhere (checked: 0 on all six pages), no sideways scroll.

## Changes ranked by effect

### Must-do

1. **Fan and AC must look different before and after.** Home. In the final stills the fan pair and the AC pair differ only by framing or not at all, while the heater, garage, gate and lights pairs are clear. Fan: blades visibly still with a dark lamp, then blurred blades and a lit lamp. AC: fan still and the wall gauge in the red, then fan blurred and gauge in the green. Without this two of seven repairs show nothing. Effort: two re-renders.
2. **Tie each caption to its clip and give the tour room.** Home. The tour runs about 2 s per repair and the AC line stayed up for two samples while the next clip played. Change the caption on the clip's first frame and hold each repair 2.8 s; cut the "Any other job goes the same way" hold from 4 s to 2.5 s so the total stays near 40 s. Effort: small.
3. **Keep every caption to one line at 1440 and two fixed lines at 390.** Home. "Businesses that want the job send a quote." and "The water heater has stopped leaking." wrap and push the controls down. Reserve the height (min-height of two lines on phone, one on desktop at 1.15 rem) and widen the caption column to the full stage width with the controls on their own row under 480 px. Effort: small.
4. **Phone: show all seven problem chips.** Home, 390. Only Garage, Water heater and Fan show; four are cut off with no hint. Make the row scroll sideways with a 24 px fade on the right edge, or use dots-only chips (44 px targets) with the name in the caption. Effort: small.
5. **Fill the privacy section at 1440.** Home. The card sits alone on the right with a 400 px empty field under the heading. Put the final "card on a table" picture behind the card at full section width, card overlapping its lower third. Effort: medium, needs the new picture.
6. **Close the loose ends.** All pages.
   - About says "Founded 2027" on a page viewed in December 2026: use the real year or remove the fact.
   - Spanish nav reads "Nosotros" where English reads "About": fine, but the Spanish hero breaks into four uneven lines; set it to three.
   - The "coming soon" message reads "This page is designed next.": change to "Coming soon."
   - Effort: small.
7. **How it works needs one staged moment.** The top Before/After slider is good; the rest is text and small cards. Make the three steps one pinned picture that changes as each step's text passes (door stuck with the message bubble, two quote cards over the garage, van at the door with "Picked"), using the story stills. Use sticky positioning only, no scroll takeover, and stack it plainly on phone. Effort: medium.
8. **Business needs a picture story and less text.** Lead with the fee calculator beside the final Business top picture; show "What you see" as the job card resting in that picture; move "How you're charged" and "How you get job requests" behind two expanders, open on request. Target 300 words visible. Effort: medium.

### Nice-to-have

9. **About: stage the name.** The timber mark is a small picture in a corner at 1440 and floats in a gap at 390. Give it a full-width band: two timbers apart, then joined, as two stills with a Before/After switch like the home page. Effort: medium, needs one render.
10. **Fee calculator feedback.** Home and Business. When the quote amount changes, the matching row should grow and the other two dim (they already dim); add the sentence "A $350 quote: you pay $25." under the box. Effort: small.
11. **Use the dusk home at the close.** Home. The closing band repeats the daytime home; the dusk picture with lit windows would end the page on a new image. Effort: small once the picture lands.
12. **Spanish.** Longer labels push the phone chips to three rows and the hero button text is long ("Revisar mi código postal"). Shorten to "Ver mi código postal" if the copy reviewer agrees, and check every caption against item 3. Effort: small.
13. **Cleaning and yard in the services list.** Home. Both show the whole home today. Use the new cleaning and yard before/after pictures. Effort: small once they land.
14. **Phone menu.** It opens over the ZIP card with the card showing dimly behind. Give the sheet a solid background to the bottom of the screen. Effort: small.

## What separates the site from 10 after all of the above

- **The inner pages borrow the home page's idea; none has its own.** Items 7 to 9 are the route.
- **Motion is clips and fades.** A site-of-the-year juror also looks for one thing that responds to the visitor continuously. The Before/After slider is the closest; one more of that kind on the home page would count.
- **Nothing has been seen on a real mid-range phone or in Safari.** A 10 cannot be claimed from an emulator.

## Constraints check

| Constraint | Status |
|---|---|
| No "Illustration" labels | Met (0 found) |
| Not tied to a city or the desert | Met in pictures and copy; Lake Havasu City appears only after ZIP 86403 |
| Motion can be paused | Pause button present and second in tab order after the ZIP box |
| Not wordy | Home 371 words, About 289: fine. How it works 435, Business 519: too long |
| No jumpy scrolling | No scroll takeover found; items 7 and 9 must keep it that way |
| No lag | Not measured, as instructed |
| WCAG AA | Not tested this round; tab order is logical and focus stays on visible items in the 24 stops checked |
