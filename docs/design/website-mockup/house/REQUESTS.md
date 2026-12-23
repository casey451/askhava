# Render requests from the page (site3), round 10

Written by the page builder on December 22, 2026. Most valuable first. Nothing here changes hero4's own files.
Same scene, light and page colour (#F7F5F0) as `hero.png`. Deliver a finished still in `stills/` (page colour behind,
soft edge) and, where it says "cut-out", also the transparent master in `stills/raw/`. The page's encoder
(`site3/build/art/encode.py`) picks files up by name.

How the page uses the frame: stage is 3:2. Words and cards cover the bottom 14% on desktop (a row from x 12% to the
right edge) and the bottom 26% on a phone; an "Example, made up." tag sits at top left. Keep the action above y 84%
(desktop) and y 72% (phone), and out of the left 10%.

| # | File name | Camera | Size | State | Used for | Why it matters |
|---|---|---|---|---|---|---|
| 1 | `spots.json` (data, not a render) | W | n/a | n/a | The six "fixed" patches and the marks on the whole home | For each of garage, heater, fan, lamps, ac, gate: the rectangle on the W plate (left, top, width, height as fractions of the frame), taken from the scene. Today they are measured by eye in `encode.py` and the gate patch is cut short because the arriving car overlaps it |
| 2 | `<scene>_broken.png`, `<scene>_fixed.png` for heater, garage, fan, lamps, ac, gate | the six close-up cameras, reframed to 3:2 | 1600 x 1067 | broken, fixed | Tap views, the services section, inner pages | Today's 800 x 640 (5:4) are upscaled about 1.4 times on a desktop and cropped top and bottom to fit the 3:2 stage |
| 3 | `home_wrong.png` | W, pixel-registered with `hero.png` | 2400 x 1600 | wrong, **car parked in the drive or absent, not on the street in front of the gate** | First picture on the site | Sharper on high-density screens; and the car on the street sits over the gate, so the gate's "fixed" patch cannot be laid without cutting the car |
| 4 | `story_stuck.png` | G | 1600 x 1067 | door stuck, car waiting, no van | Beats 2 to 4 of the story (request, quotes, pick) until the loop clip exists; the poster for `02_stuck_loop` after | Today those beats use the garage close-up, so the picture cuts to camera G when the van arrives |
| 5 | `story_repair.png`, `story_garage_fixed.png` | G | 1600 x 1067 | as now | Beats 5 and 6; How it works page | Larger; keep the figure and the door above y 84% |
| 6 | `dusk.png` (cut-out, shadow in alpha fading out before the frame edge) | W turned about 25 degrees toward the garage side, 10% lower | 2400 x 1600 | pristine at dusk: sun off, low blue sky light, every window and the carriage lamps warm, garage closed, no van, no car on the street | Home page closing section, on #1E2926 | Today it is the daylight cut-out on a dark ground: it reads, but it is not night |
| 7 | `page_business.png` | New camera at the van: three-quarter view of the open back of the service van at the kerb, toolbox on the ground, the house soft behind; no figure | 1600 x 1067 | pristine house, van present | Top of "For businesses" | That page now opens on the leaking heater, which is the homeowner's picture, not the business's |
| 8 | `page_how.png` | New camera, high three-quarter view down onto the mailbox, the front path and the gate, house soft behind | 1600 x 1067 | pristine | Top of "How it works" | Gives that page its own picture instead of the garage close-up it shares with the story |
| 9 | `page_privacy.png` | Close on the front of the house from the street: closed front door, drawn curtain in one window, mailbox with its flag down | 1600 x 1067 | pristine, evening light | Beside "What stays private" on the home page | The privacy section has no picture because nothing in the set says "private" |
| 10 | `heater_work.png` | heater close-up camera, 3:2 | 1600 x 1067 | puddle still there, toolbox and the figure at the heater | Lets the story's lead switch to the water heater (one word of config) without losing the "business at work" beat | Needed if garage doors stay closed at launch |
| 11 | `timbers.mp4` and `timbers_end.png` | Orthographic, straight down, the mark's outline filling 67% of frame width, centred | 1200 x 1080, 96 frames at 24 fps | Two spruce timbers cut to the exact outline of the two halves of the Laftly mark (`site3/assets/img/laftly-mark-evergreen.svg`, extruded 60 mm, 2 mm bevel). Frames 1 to 12 apart (upright piece 18% of frame width left and 6% up, bar 22% right and 8% down, each turned 5 degrees); 13 to 54 slide together, ease in and out; 55 to 60 a 1.5% overshoot and settle; 61 to 96 hold | The name moment on the home page; About | Today it is a still that dissolves to the logo. The joined outline must sit where today's render sits: 16.7% to 83.9% of frame width, 16.2% to 79.9% of height |

## Clips

The player takes these names as they are, from anywhere under `hero4/` (`NN_name.mp4`, H.264, faststart, no audio):
`01_pushin`, `02_stuck_loop` (loops), `03_van`, `04_door`, `05_repair`, `06_carin`, `07_pullback`, `08_fix_heater`,
`09_fix_fan`, `10_fix_lamps`, `11_fix_ac`, `12_finale`, `13_idle_loop` (loops). A missing clip is skipped and its beat
shows the still, so rough clips can land one at a time. Wanted in addition: `14_fix_gate` (the gate is the sixth
problem and has no clip). Beat lengths on the page today: opening 2.6 s, request 3.2, quotes 4.2, pick 3.0, work 3.2,
done 2.8, each quick fix 1.7; tell the page builder each clip's length and the page's timings will be set to match.
3:2 at 1200 x 800 for desktop, 800 x 534 for phones if a second size is made (name it `NN_name.m.mp4`).

## Round 11 note (site side)

- Received and in use: the 13 animatic clips with posters and manifest, and the new 3:2 `garage_broken` / `garage_fixed` (item 2, garage only; the other five close-ups are still 5:4).
- The site re-imports with one command (`python3 build/build.py --art` in site3). Keep the same file names; a clip in a folder not named "animatic" replaces the rough one.
- Still wanted for the clips: a gate clip (`fix_gate`, any free number), since the gate is the one quick fix shown as a still; posters at the final clip size; and the wide clips (07 to 13) framed exactly like `home_wrong.png` / `hero.png`, so the cut between the sharp still and the clip does not shift.

## Round 13 requests (site side): three, all small

| # | File | Camera | Size | State | Where it goes |
|---|---|---|---|---|---|
| R13-1 | `table_card.png` | close on the kitchen table, slightly above, 3:2 | 1200 x 800 | pristine; a blank cream card (about a third of the frame, lying flat, no text on it) and a phone beside it | Home, "What stays private": the page lays its own job card over the blank one, so the card sits in the home. No text in the render, the words are HTML |
| R13-2 | `yard_broken.png`, `yard_fixed.png` | the lawn and front path from the gate side, 3:2 | 1200 x 800 | overgrown and dry; then mown and green | Services list, "Yard care" (today it shows the whole home) |
| R13-3 | `clean_broken.png` | kitchen and living room from the open side, 3:2 | 1200 x 800 | lived-in: dishes out, cushions down, a rug askew. No dirt close-ups | Services list, "House cleaning" (today it shows the whole home; it used to borrow the bedroom fan shot, which was wrong) |

Also still wanted from the round 12 note: a phone-size poster beside each final clip (`NN_name.m.webp`, 800 x 534).
If clips 08 to 12 are renumbered, keep the problem's id as the last word of the name (`..._heater`, `..._fan`, `..._lamps`, `..._ac`, `..._gate`): the page then finds them without a config change.

## Round 14: what the site still wants, in priority order (this list replaces the order of the earlier ones)

1. **Final clips 01 to 14** in `web/story/` as `NN_name.mp4` (1200 x 800) and `NN_name.m.mp4` (800 x 534), same names as the rough cut. The site imports only from `web/story/` and `web/animatic/`. Its byte cap is now 200 KB a second wide (150 to 400 KB a clip) and 110 KB a second on a phone (90 to 240 KB); a clip under its cap is used untouched, so encode to those and nothing is re-encoded.
2. **A poster beside each final clip**: `NN_name.webp` at 1200 x 800 and `NN_name.m.webp` at 800 x 534 (first frame). They are the stills for reduced motion and slow connections, so they are seen.
3. **`manifest.json` in `web/story/`** with each clip's seconds, as in the animatic folder. The page times its words from it (quick fixes: words land 37% in, then 0.8 s on the last frame; the lawn's line lands 37% into `12_finale`).
4. **`table_card.png`** (R13-1): the kitchen table with a blank cream card and a phone, 1200 x 800. The one render that would put the privacy card "in the home".
5. **Close-up pairs for heater, fan, lamps, ac, gate at 3:2, 1600 x 1067** (the README says they now exist as the fix clips' first and last states; the site has only the garage pair at 3:2 so far).
6. **`yard_broken.png` / `yard_fixed.png`** (R13-2), 1200 x 800: dry lawn, then sprinklers on and green. Would let the Yard button open a before / after like the other six instead of replaying the finale.
7. **`clean_broken.png`** (R13-3), 1200 x 800, for "House cleaning" in the services list.
8. **Dusk home on a transparent ground** for the dark closing band, 1200 x 800.
9. `timbers.mp4`: only if everything above is done. The dissolve is fine.

Not needed any more: `story_stuck.png` (the loop's poster does that job), a separate gate clip (it exists), the patch rectangles (they came as `spots.json`).

## Round 24 (site3): pictures the new layouts wait on

1. `timbers_apart` and `timbers_joined`: two stills for the About name story, 1600x1440 each (10:9, the shape of the
   present joint picture), same camera, light and wood as `joint`. Joined = the present corner joint, exactly where it
   sits now (the site lines it up with the mark). Apart = the same two timbers pulled about one timber-width apart along
   their own lengths, notches showing, nothing else in frame. Page-colour background (#F7F5F0), soft contact shadow only.
2. `page_business` (3:2, 1600x1067): still wanted. Leave the lower-left third calm (floor, wall or lawn): the fee
   calculator card sits over it.
3. `how_wide` (3:2, 1600x1067), optional: the garage with the door stuck, framed with the house in the left 55% and calm
   ground on the right 45%, so the job card and quote cards on How it works cover nothing that matters. A matching
   `how_wide_work` (worker at the door, same camera) for step 3.
4. Unchanged from earlier rounds: `dusk`, `page_privacy`, yard pair, close-up pairs, final clips in `web/story/`.

## Round 25 (site3): file names the site picks up by itself (`python3 build/build.py --art`)

Drop these in `stills/` or `stills/raw/` under these names; no layout work is needed after:
`timbers_apart`, `timbers_joined` (About top; joined must sit exactly where `joint` sits now), `how_wide`,
`how_wide_work` (How it works steps; keep the lower right third calm, the quote cards sit there), `page_business`
(calm lower-left: the calculator covers about the lower-left quarter), `page_privacy`, `dusk`, `yard_broken`/`yard_fixed`.
