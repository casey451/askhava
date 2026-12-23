# Laftly media plan

**Round 8 (December 22, 2026, later): the photoreal home from `../hero4/` is now on the pages.** Sections 0.1 to 0.3 below are current. Sections 1 to 6 are the round 7 plan and still hold for style, Runway directions for later pages, sizes and the review checklist; where they describe the line drawing or the old order, this top part wins. Nothing has been generated on Runway and no credits are spent until Casey says go.

## 0.1 What is on the pages now

| Where | Picture | State |
|---|---|---|
| Home, first screen | The miniature home; the story plays on it in stills (garage door found, quotes, pick, the business at work, done, water heater done, whole home) | Real hero4 renders, encoded here. 800 px close-ups are upscaled on desktop; the whole-home master in use is 1200 px |
| Home, services | The same pictures, one per service | Real; Yard care shows the whole home |
| Home, privacy | The garage and mailbox close-up, door closed | Real |
| Home, the name | Earlier photoreal timber render, cross-fading to the logo | Real still; a moving version is specified below |
| Home, closing | The home cut out on a dark ground | Real, but daylight on dark. A true dusk render is requested |
| About, top | The timber render (round 10; the wide home is no longer on any inner page) | Real |
| How it works | Garage close-up, before and after | Real, 5:4 at 800 px; its own picture is requested |
| For businesses | Water heater close-up | Real, 5:4 at 800 px; its own picture is requested |
| About, the name | The timber render | Real |
| Link preview | Old share image | Still to make: the home with the logo and slogan |

No caption says "Illustration". The story's quote cards carry "Example, made up." because that is a fact about the data.

> **Round 13:** three small renders asked for in `../hero4/REQUESTS.md` (kitchen table with a blank card for the privacy moment; yard care; house cleaning). Until they land, Yard care and House cleaning show the whole home.
>
> **Round 12:** second rough cut (14 clips, gate included), 2400 x 1600 plates and hero4's `spots.json` are in. Finals arrive as `hero4/web/story/NN_name.mp4` and `NN_name.m.mp4`; the same command imports them under a byte cap (PLAN.md 24.5).
>
> **Round 11:** the story now plays hero4's rough clips (`../hero4/web/animatic/`, 480 x 320); the beats' stills are the clips' own first frames. Bring in the second pass with `python3 build/build.py --art`. See PLAN.md section 22.

## 0.2 Renders still needed

> **Round 10: the current, ordered request list is `../hero4/REQUESTS.md`** (eleven items, most valuable first, with camera, size and state for each, and the clip file names the player expects). The stage is now 3:2, so close-ups are asked for at 1600 x 1067. The table below is the round 9 list, kept as the record.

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

## 0.3 Where words sit on the story pictures (for the camera)

Revised in round 9. Fractions of the 5:4 frame.

| | Words and cards cover | Keep the action inside |
|---|---|---|
| Desktop | A row along the bottom, y 86% to 98%, from x 12% to the right edge; the "Example, made up." tag at top left, x 12% to 32%, y 3% to 8% | Anything above y 84% |
| Phone | The bottom quarter, y 74% to 98%, full width; the tag at top left | Anything above y 72% |

On the whole-home plate the model should fill the frame (the planned 94% framing). Until then the page crops to the model with `fit` in the config. A small model figure appears in the story; it has no face that reads at that size and must stay that way. No text, logos, plates or house numbers in any render.

## 1. What is on the pages now, and what would be better

In plain words, picture by picture.

| # | Where | On the page now | What would be better | Why |
|---|---|---|---|---|
| 1 | Home, first screen: the home | A clean line drawing of a two-storey house cut open (garage, utility room, kitchen, living room, bedroom, bath), drawn here as a stand-in. It pushes in to four problems and shows each one fixed | The photoreal cutaway home the other artist is making in `../hero4/`: a real-looking house with its front wall away, warm morning light, that turns to each problem and shows it put right. An ordinary American house: pitched roof, siding or brick, a lawn, one leafy tree. No palms, cactus, pool or lake | This is the one picture that has to stop a visitor. A drawing explains; a photoreal miniature that moves makes people lean in |
| 2 | Home, the four problems | Still pairs cut from the drawing: water heater leaking then dry; ceiling fan stopped then turning; kitchen outlet dead then lit; AC blowing warm then cool | Four short clips, 3 to 4 seconds each, that start on the whole home, travel to the problem, and end with it fixed. First and last frames are exported as stills so the page can show them instantly | The owner asked for it to "turn and show you the water heater going out". Clips decode on the graphics chip, so they are smoother than anything drawn live |
| 3 | Home, garage door | A fifth scene exists in the files (door stuck, then closed) but is switched off | Keep it made and switched off until garage doors open in the catalog, then switch it on in the config | Garage doors are not open at launch (`launch_open: false`). Showing it would promise a service we don't take yet |
| 4 | Home, after the tour | The same drawing in evening light with every problem fixed | A last still of the photoreal home at dusk, windows lit, nothing wrong | A calm picture to rest on. It is also what a slow connection sees at the end |
| 5 | Home, the name | Two flat wood-coloured shapes (the two halves of the logo) slide together, turn evergreen, and the word Laftly arrives | Two real spruce timbers, lit from the side, rendered as a 5-second clip that ends exactly on the flat logo. Keep today's version as the fallback | Real wood grain and a small shadow would make the "click" feel physical. It must end on the exact logo shape, which is why it should be rendered from the logo's own outline and not generated freely |
| 6 | About, "Named for a joint" | A 3D render of two notched timbers seen from above (made earlier in Blender) | A photograph-quality close view of a real lafted log corner in low sun, with one squared log clearly sitting in the notch of the one below | It is the one place the page talks about real carpentry, so it should look real |
| 7 | Link preview (the picture shown when the site is shared) | The old share image | The photoreal home with the logo and the slogan beside it | It is the first thing most people will ever see of Laftly |
| 8 | Later pages: one picture per everyday service | None yet | Six quiet photographs: under a kitchen sink (plumbing), an outdoor AC unit beside siding (AC and heating), a breaker panel with its door closed (electrical), a door being hung (handyman), a just-cleaned living room (house cleaning), a mown lawn with a clean edge (yard care) | The services people ask for most come first, everywhere |

## 2. The home: delivery list for the hero4 artist

The player is built and waiting. It needs these files in `assets/hero/`, named as below, and nothing else changes except the one config block at the top of `build/src/boot.js`.

| File | What it is | Size |
|---|---|---|
| `home.avif`, `home-800.avif` (+ `.webp` of each) | The whole home, every problem showing. This is the first picture a visitor sees | 1600 x 1200 and 800 x 600. The small one under 40 KB, the large under 110 KB |
| `home-done.avif` (+ `.webp`) | The whole home, everything fixed, evening | 1600 x 1200, under 110 KB |
| `<scene>-a.avif` | The scene as found (first frame the close view rests on) | 1200 x 900, under 70 KB |
| `<scene>-b.avif` | The scene put right (the clip's last frame, exactly) | 1200 x 900, under 70 KB |
| `<scene>.mp4` | The clip: whole home, the turn to the problem, the fix. First frame equals `home`, last frame equals `<scene>-b` | 1200 x 900, 24 or 30 fps, 3 to 4 s, no sound, H.264 "fast start"; under 450 KB each |

Scenes: `heater`, `fan`, `outlet`, `ac`, and `garage` (made, kept off). All frames 4:3, the same camera height and the same light in every still, the house in the same place in `home` and at the start of every clip, so the pictures join without a jump. Leave the page colour (#F7F5F0) around the house so the picture has no visible edge.

For each scene also give the part of the whole-home picture it shows (left, top and width as fractions). The player uses it to push in gently when a clip is not available (slow connection, data saver, reduced motion).

What the player already does: shows the first picture at once; loads the first scene only after the page has painted and only while the picture is on screen; loads the next scene ahead of need; plays one thing at a time; pauses off screen and with the pause button; goes straight to the fixed still for people who ask for less motion; plays no clips on Save-Data or 2G connections.

## 3. Style for every generated picture

**Look.** Editorial interiors and architecture photography. Natural light, early morning or the last hour before sunset, low from one side so siding, wood grain and brick show their texture. Calm, lived-in, tidy but not staged. Nobody in frame.

**Homes.** Ordinary American houses that could be anywhere: two-storey with a pitched shingle roof and lap siding, a brick ranch, a craftsman bungalow with a porch. Lawn, a leafy tree, a concrete drive. Never a regional landmark, never desert planting, palms, a pool as the subject, a lake or a boat.

**Palette.** Warm ivory (#F7F5F0 to #E9E2D3), honey oak and spruce, pale stone, matte black in thin lines, small brushed brass touches, deep evergreen (#245849) in a door, plants or one textile. No saturated blue, no teal-and-orange grading.

**Camera.** Full-frame look. 35 mm for rooms, 50 mm for vignettes, 85 mm for details. Tripod height, straight verticals, level horizon. Fine natural grain.

**Never.** People, faces, hands, pets, text, letters, logos, signage, brand names, vehicles with lettering, license plates, house numbers, clutter, construction mess, HDR, plastic or waxy surfaces, warped straight lines, extra chair legs, melted details.

**Paste-in style line.**
> Editorial architecture photograph, natural low side light, warm ivory, honey oak, pale stone, matte black and small brushed brass accents, deep evergreen, calm and lived-in, nobody present, full-frame 35 mm, f/4, straight verticals, fine film grain, soft open shadows.

## 4. Ready Runway directions

Stills first, then image-to-video from the approved still. National homes and common jobs come first. "Style line" means paste the line above.

### Wave 1: the first screen

| ID | Kind | Direction | Camera and motion | Length | Notes |
|---|---|---|---|---|---|
| H0 | Still (reference, if hero4 needs one) | A finely made architectural scale model of a two-storey American family house with its front wall removed, showing a garage with a white tank water heater, a kitchen, a living room, a bedroom with a ceiling fan and a bathroom; an outdoor AC unit beside the right wall; small lawn and one leafy tree; set on a plain warm ivory surface with a soft shadow; morning side light. Style line | 50 mm, three-quarter view from slightly above | Still, 4:3 | The house must not look like any one region. Reject palms, cactus, stucco-and-tile roofs |
| H1 | Clip | From H0. The camera moves in slowly to the garage corner where the water heater stands with a small puddle under it and a drip falling. The puddle dries, the drip stops, the pilot window glows steady | Slow push in and slight turn, then hold | 4 s, plays once | Last frame is `heater-b` |
| H2 | Clip | From H0. The camera moves in to the bedroom. The ceiling fan hangs still with one blade low; it straightens and begins to turn slowly | Slow push in, hold | 4 s, once | Last frame is `fan-b` |
| H3 | Clip | From H0. The camera moves in to the kitchen counter. A wall outlet is dark and the lamp plugged into it is off; the lamp comes on and warm light falls on the counter | Slow push in, hold | 3 s, once | Last frame is `outlet-b` |
| H4 | Clip | From H0. The camera moves to the outdoor AC unit by the side wall. Heat shimmers above it and the fan is still; the fan starts and the shimmer clears | Slow push in and a few degrees of turn, hold | 4 s, once | Last frame is `ac-b` |
| H5 | Clip (kept off) | From H0. The camera moves to the garage door, stuck half open and crooked; it levels and closes | Slow push in, hold | 4 s, once | Do not switch on before garage doors open in the catalog |
| H6 | Still | H0 at dusk: every window lit warm, nothing wrong anywhere, sky pale | Same camera as H0 exactly | Still | `home-done` |

### Wave 2: the name

| ID | Kind | Direction | Camera and motion | Length | Notes |
|---|---|---|---|---|---|
| N1 | Clip, rendered not generated | Two squared spruce timbers on warm ivory, cut to the exact outline of the two halves of the Laftly mark. They slide together and seat with a small settle; a soft shadow closes between them. Then the wood fades to flat evergreen | Locked off, straight down | 5 s, once; holds on the last frame | Render from the logo outline (Blender or similar) so the last frame is the logo exactly. Runway cannot be trusted to keep that outline. Poster: last frame |
| N2 | Still | A real lafted log wall corner in low raking sun: squared spruce logs, each one notched to sit on the one below, tight joints, end grain visible, pale sky beyond. Style line | 85 mm, eye level, shallow depth | Still, 4:3 and 1:1 | About page, replaces the 3D timbers |

### Wave 3: one picture per everyday service (for the pages built next)

| ID | Service | Direction | Lens | Ratio |
|---|---|---|---|---|
| S1 | Plumbing | Under a kitchen sink with the cabinet doors open: tidy white drain pipes, two braided supply lines, a brass shut-off valve catching the light, an empty bucket to one side. Style line | 50 mm | 4:3 |
| S2 | AC and heating | An outdoor AC unit on a concrete pad beside pale lap siding, trimmed lawn, a hose bib, morning side light, leaf shadows on the wall. Style line | 35 mm | 4:3 |
| S3 | Electrical | A grey breaker panel with its door closed on a garage wall, a neat conduit rising from it, a work light off on a shelf. Style line | 50 mm | 4:3 |
| S4 | Handyman | An oak interior door half hung in its frame on new brass hinges, a level leaning against the jamb, a few shims on the floor, soft window light. Style line | 35 mm | 4:3 |
| S5 | House cleaning | A living room just cleaned: vacuum lines in a pale rug, a clear oak coffee table, a folded throw on the sofa, sun on the floor. Style line | 35 mm | 4:3 |
| S6 | Yard care | A freshly mown lawn with a clean edge along a concrete walk, a leafy tree and the corner of a sided house, long morning shadows. Style line | 35 mm | 4:3 |
| S7 | Link preview | H0 placed right of centre on warm ivory with space on the left for the logo and the slogan, which are added afterwards as vector art, never generated | 50 mm | 1200 x 630 |

## 5. Sizes and weights

| Use | Deliver | Weight |
|---|---|---|
| First-screen still | AVIF and WebP at 800 and 1600 wide, 4:3 | Under 40 KB and 110 KB |
| Scene stills | AVIF and WebP at 1200 wide | Under 70 KB each |
| Clips | H.264 MP4 "fast start", 1200 x 900, no audio track | Under 450 KB each |
| Service pictures | AVIF and WebP at 640, 960, 1440 wide | 40 / 75 / 130 KB |

The first view of the home page is 123 KB today. With the photoreal first still it must stay at 200 KB or less, so the 800-wide still has 40 KB to spend on a phone and the 1600-wide one about 110 KB on a desktop.

## 6. Review checklist for every generated file

1. Could this home be in any state? If a visitor could name the region, reject it.
2. No people, text, logos, lettering, plates or house numbers.
3. Straight verticals, no melted or repeated details.
4. First frame and last frame match their stills pixel for pixel where the plan says they must.
5. Weight is under the limit above, measured on the delivered file.
6. Alt text is written, in English and Spanish, and says what the picture is without claiming it is a real job.
