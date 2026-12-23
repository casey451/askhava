# Design review, round 27 (cold juror)

Site: `/tmp/claude-0/s/471770139541/scratchpad/pub3`, December 23, 2026. Scored before opening round 22.
Screenshots: `/tmp/claude-0/s/471770139541/scratchpad/r27/` (s_film_d / s_film_p = film; t1 to t5, u1 to u3 = interactions, Spanish).

**Run:** Chromium only, 1440x900 and 390x844. Whole film at about 0.7 s steps; 3 of 7 problem chips; Before/After; ZIPs 12, 86403, 60601; both sliders (moved by setting the value, not by finger-drag); calculator; How it works steps; phone menu; four Spanish pages; pause (the clip stops). One look each at 1920, 768, 320 and reduced motion (home only). axe on the four English pages and Spanish About, both widths: 0 violations.
**Not run:** real phone, Safari, Firefox, screen reader, speed. My server is stopped; no site file changed.

## Scores (Site of the Day is about 7.5; nobody gets a literal 10)

| Page | Desktop | Phone | Why |
|---|---|---|---|
| Home | 8.4 | 8.0 | One memorable idea, a strong first screen, useful ZIP box. Held back by smudged picture edges, a heater that looks on fire, and repairs with no person (known). On phone the problem chips start below the first screen |
| How it works | 7.6 | 7.6 | The pinned picture that changes with each step is right. Desktop: a label sits on top of a sentence. Phone loses the picture and becomes a long read |
| For businesses | 8.0 | 7.9 | Clear promise and a calculator that answers at once. After the first screen it is all cards and rules; no second picture |
| About | 8.6 | 8.5 | Two timbers turning into the mark is the best idea on the site. Middle positions show double edges; the lower half is plain |
| Spanish | about 0.1 lower | About: 7.0; others about 0.1 lower | Layout holds, except the About headline is cut off on phone |

Overall 8.2. With the must-dos and the new film done well I would expect about 8.8 to 9. That is a forecast.

## Broken (fix first)

1. **How it works, desktop, English and Spanish: "A made-up example." covers part of "Your number is never shared. Your first name and address go only to the..."** The second quote card also hangs over the green band. It stays that way for the rest of the scroll. Cause: `.qv` has `translateY(34%)` in `assets/pages.css`. Measured: tag 564 to 595 px, paragraph box starts at 567.
2. **Spanish About, phone: "Sin llamar a medio mundo." is cut off at the right edge.** The line ends at 415 px on a 390 px screen.
3. **Home: the repaired home goes back to a brown lawn.** After the film ends on green grass, tapping Gate, Lights or Water heater shows "After" pictures with dry grass.
4. **Home, desktop: a thin grey vertical line shows right of the picture** (x = 1379, y about 190 to 630) when a problem chip is open. The clips also sit on a very faint paler rectangle.
5. **Small:** jumping straight past the steps on How it works (not scrolling through) leaves the picture on step 1 beside step 3's text.

## Ranked changes

### Must-do

1. **Fix the five items above.**
   - Quote cards: remove the 34% shift so both cards end inside the picture, at least 24 px above the green band. Put "A made-up example." at the picture's top left, as the home film does.
   - Spanish About: let the first line wrap under 480 px ("Sin llamar / a medio mundo.").
   - Lawn: re-render the "after" close-ups with green grass for use once the film has finished; or, cheaper, crop the grass out.
   - Line: inset or clip the picture layer by 2 px and match its background to the page's #F6F5F0.
   - Steps: choose the step from scroll position on load and on every jump, not only when a step crosses the screen.
2. **Replace the smudged picture edge everywhere.** Home film close-ups, services, privacy, How it works, Business. The blurred, darkened, rounded edge reads as an old photo effect beside the crisp cut-out house, and it is the most repeated picture treatment on the site. Use a clean 28 px rounded frame for every room close-up (`overflow:hidden`, no feather), and keep cut-outs with a real ground shadow for whole-model views. In the film, grow the frame in over 300 ms as the camera pushes in and fade it out on the pull-back. Biggest craft gain for the least work.
3. **Make the mended water heater look safe.** Home film and Water heater chip. The fix currently lights the tank and floor orange, so "fixed" looks like a fire. Cut the glow by about 80%: a small blue flame behind the window, no orange on floor or walls. Show the fix as a dry floor and an empty bucket, in the same daylight as "before". The storyboard's "burner glows, warm light on her face" should change to match.
4. **Phone: bring the story and its controls into one screen.** At 390x844 the controls end at the bottom edge and the chips start below it. Put caption and three buttons on one row (caption two lines at most, buttons 44 px), and make the chips one sideways-scrolling row with a 24 px fade. Saves about 100 px, so the first chips show without scrolling.
5. **Let the new people be seen.** In the pick and van scenes, the quote cards cover the lower third and the picked card covers the van's front. Once "Picked" has shown for 1 s, shrink that card to a one-line tag (about 40 px high, top left under the example tag). Otherwise the homeowner and worker will be acting behind a card.
6. **Give How it works its picture on phone.** Phone shows only cards between long paragraphs. Put one 16:10 garage picture above each step (stuck door, same door with job card overlapping by 40 px, van with worker), not pinned. Move each side-barred note ("You see the request before it goes out...", "The business you pick then has to confirm...") behind the existing plus-button pattern. About a third fewer visible words in the steps.

### Nice-to-have

7. **About: remove the double edges.** Pictures cross-fade between 20 positions, so stopping midway shows two overlapping timbers. When the slider rests, settle on the nearest whole picture within 120 ms; or render 40 positions and drop the fade. Also make the thumb 24 px with a 44 px touch area; it looks like a form control, not an invitation.
8. **Business: a second picture.** Set the job card on a worker's view (van seat or tailgate, no logo), card overlapping the lower third, as home does with the kitchen table. Merge "By email" into the same section.
9. **Home: stop repeating the logo build.** The timber mark near the bottom becomes the Laftly logo; the new film ending will do the same. Keep the film's version and make this one a still pair of timbers with the one-line meaning.
10. **Privacy card: start covered.** It opens with the sample phone number visible and then covers it, under the words "Never shared". Begin with the bars in place and animate only the two that open.
11. **Desktop hero: line up the edges.** Chips start at x = 643, caption and progress bar at x = 683. Start all three at 683. Shorten "The water heater has stopped leaking." to "The leak has stopped."; it wraps and pushes the steps strip down 6 px.
12. **Selected chip keeps a hollow dot under "After".** Fill it when the repair shows as done.
13. **About facts:** "One area at a time" breaks over three lines in a narrow column. Give it the widest column. "Founded 2027" still reads oddly in December 2026.
14. **Phone menu:** clean but bare; the lower half is empty. Set links in the serif at 28 px and add "Check my ZIP" at the bottom.

## Excellent: do not touch

- The headline, its type and the first desktop screen's structure.
- The model home itself: light, scale, materials, the crooked door, the sprinklers.
- One job told as problem, quotes, pick, work, done; then "Your turn. Where's the job?"
- ZIP answers: open and not-open are both useful, and the ZIP stays in the header.
- About's timber-to-mark slider as an idea.
- The privacy card and its Before / After switch.
- The fee calculator with its plain sentence and highlighted row.
- The dusk house at the close; the palette; the type pairing; the plain, honest copy.
- The locked picture on How it works: it changes without taking over the scroll.

## Since round 22

Scores are not directly comparable: this was a cold read. Round 22 gave Home 8.6, How it works 7.8, Business 7.6, About 7.6. Business and About are clearly better. My lower Home and How it works numbers come from the edge treatment, the heater and the overlap, not from a proven step back.

| Round 22 item | Now |
|---|---|
| 1 Fan and AC must differ before/after | Not settled: seen in the film, before/after pairs not opened |
| 2 Captions tied to clips, slower tour | Mostly done: captions change with the clip, about 3 s each. The whole film is now about 50 s |
| 3 Captions fit | Partly: phone fine; "The water heater has stopped leaking." still wraps on desktop with a chip open |
| 4 All seven chips on phone | Done, but they start below the first screen |
| 5 Fill the privacy section | Done |
| 6 Loose ends | Partly: "Coming soon." is in the text and the Spanish hero is three lines; "Founded 2027" is still there |
| 7 How it works staged moment | Done on desktop, with the overlap bug; phone has no pictures |
| 8 Business: picture and less text | Mostly done; calculator leads, rules are behind expanders. Still needs a second picture |
| 9 About: stage the name | Done, and now the best page |
| 10 Calculator sentence | Done |
| 11 Dusk home at the close | Done |
| 12 Spanish | Button shortened; the About headline cut-off on phone is open |
| 13 Cleaning and yard pictures | Done |
| 14 Phone menu background | Done |

Constraints: no "Illustration" labels; no city named until 86403 is entered; no scroll takeover; the film pauses; axe clean. Lag not judged. Wordiness: Home and About good, How it works still long.
