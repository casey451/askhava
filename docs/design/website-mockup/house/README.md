# Laftly hero: the miniature home (hero4)

A path-traced miniature of an ordinary American home, cut open on one side, on an oak base that sits on the page.
Blender 5.3 Cycles, CPU, OpenImageDenoise. Every texture is procedural; no people's likenesses, brands, text or address.
Status: **stills done; story animatic done; the long render waits for a go.**

## Files

| Path | What |
|---|---|
| `stills/raw/hero.png` (+ `hero_page.png`) | Pristine finale, whole home, 2400x1920 master. RGBA with the shadow in alpha, and the same flattened on the page colour. |
| `stills/raw/home_wrong.png` | Opening home with everything wrong (same camera as `hero.png`), 1200x960. |
| `stills/raw/story_repair.png`, `story_garage_fixed.png` | Lead story: van at the kerb and the figure at the stuck door; then the door open and running. 800x640. |
| `stills/raw/<scene>_broken.png`, `<scene>_fixed.png` | Close-ups for heater, garage, fan, lamps, ac, gate. 800x640. |
| `stills/*.png` | The same, finished (lamp bloom + soft edge into the page), plus `contact_sheet.png` and two layout mock-ups. |
| `web/hero_d.webp`, `web/hero_m.webp`, `web/wrong_d.webp`, `web/wrong_m.webp` | LCP images with real alpha (model + soft shadow on transparent), 1200x960 (<=130 KB) and 640x512 (<=90 KB): pristine and opening. |
| `src/lib.py` | materials and mesh helpers |
| `src/house.py` | base, street, lawn, garage, shell, roof, fence and gate, AC, trees |
| `src/rooms.py` | utility + water heater, kitchen, living room, loft bedroom + fan, car, van, figure |
| `src/stage.py` | light, cameras (`VIEWS`), states (`HOME`, `WRONG`, `PRISTINE`, ...), render and finishing |
| `src/anim.py` | phase B frame renderer (resumable, per clip) |
| `src/encode.py` | frames to MP4/WebM/poster within byte budgets |
| `src/finish_stills.py`, `src/post.py` | still finishing, web hero images, mock-ups |

Render a still: `cd src && python3 stage.py --jobs hero:pristine:../stills/raw/hero.png:2400x1920:48`
(job = view:state:output:size:samples; states: home, wrong, repair, garage_fixed, pristine, broken, fixed).

## Page colour

Renders are composited on `#F7F5F0`, which is `--ivory` in `site3` CSS (the brief's "#F6F5F0" is not in the site).
Stills (PNG): edge pixels are exactly 247,245,240. The web hero images are WebP with alpha, so they need no colour match at all. Video: 8-bit limited-range H.264 cannot store that colour; the nearest it decodes to
is 246,244,240 (one level out on red and green). So the page must not rely on the video's own edge:
put a CSS mask on the stage (`mask-image` radial/linear gradient, 6 to 8 % feather) so the real page shows through at the rim.
Frames already fade to the page colour inside a rounded soft edge, so the mask only has to hide a one-level difference.

## The story (one continuous world, about 23 s) — ANIMATIC DONE, final not rendered

Two cameras: **W** (whole home, `VIEWS['hero']`) and **G** (garage, `VIEWS['story']`). Stage is 3:2. The request and quotes are HTML on the page.
The world is one state machine (`src/story.py: state()`): fixed things stay fixed in every later frame.

| Clip | Camera | Frames @30 | Seconds | What happens |
|---|---|---|---|---|
| `01_pushin` | W to G | 45 | 1.5 | from `home_wrong` into the garage; eased, motion-blurred |
| `02_stuck_loop` | G | 30 (loops) | 1.0 | the door heaves, drops back with a judder, a carriage lamp flickers; hold while the page shows request, quotes, pick |
| `03_van` | G | 60 | 2.0 | plain van rolls in from the right and settles at the kerb |
| `04_door` | G | 84 | 2.8 | the repair person comes round from the kerb side of the van (hidden behind it at first), walks up the drive carrying the toolbox and the folded stepladder, sets the toolbox down in passing, stands the ladder, reaches up |
| `05_repair` | G | 60 | 2.0 | two strokes, door levels, glides open, garage light on |
| `06_carin` | G | 201 | 6.7 | he lowers his arm, turns, folds the ladder to his side, lifts the toolbox in passing, walks back behind the van (frames 0 to 66); the van pulls away; the car arrives, turns in, the door shuts, carriage lamps on |
| `07_pullback` | G to W | 45 | 1.5 | garage fixed, everything else still wrong |
| `08_fix_heater` | W to near heater | 54 | 1.8 | push toward the utility room (0.67 s); leak dries, burner glows (0.73 s); hold (0.4 s) |
| `09_fix_fan` | to near fan | 54 | 1.8 | fan levels and spins, curtains stir; hold |
| `10_fix_lamps` | to living room | 54 | 1.8 | lamps come on; hold |
| `11_fix_ac` | to AC | 54 | 1.8 | fan spins, dial falls to cool, haze goes; hold |
| `14_fix_gate` | to gate | 54 | 1.8 | gate lifts and latches; hold (plays before the finale) |
| `12_finale` | back to W | 66 | 2.2 | **the yard is the seventh repair**: three pop-up sprinklers come on and the green spreads out from each head while the camera pulls back; shutter straightens, flowers open, every window warms; ends on the pristine home |
| `13_idle_loop` | W | 36 (loops) | 1.2 | fan and AC keep turning on the pristine home |

Film length: 25.1 s with the stuck loop once. **Page: hold the last frame of each of 08, 09, 10, 11, 14 for 0.8 s before starting the next clip** (the last frame is a settled picture; fan and AC are motion-blurred so a held frame still reads as turning). That gives each tour line 2.6 s and a story of about 29 s plus the request/quote holds. Earlier figure: 23.4 s (the joined animatic file runs 27 s because it repeats that loop four times and the idle loop twice); the page holds that loop as long as its request and quote cards need.

### Round of Dec 22 afternoon: what changed and why

- **Tour pace.** Kept the push-ins (a wide pull-back with five repairs in turn was weighed and rejected: on a phone heater, fan and AC are a few pixels on the wide view, so the cure would be told only by the caption). Slowed them instead: each fix clip is 54 frames (glide 20, cure 22, hold 12) and the page adds a 0.8 s freeze on the settled last frame. Render cost of the whole change, yard included: +51 frames, about 8%.
- **Lawn.** The yard is now a repair that is seen: sprinklers pop up in `12_finale` and the lawn greens outward from each head. Clips 01 to 07 are untouched (dry lawn throughout, as rendered).
- **Fan and AC read as turning.** Story fan speed is now 62 degrees a frame and the AC 70 (both loops still close in 36 frames), so the blades smear into a disc; curtains billow more.
- **Close-up pairs** (`<scene>_broken/fixed`, 1600x1067) are now the first and last frame states of the matching fix clip, so they sit in the story world: dry lawn, garage already shut, earlier fixes already made.
- **Roof bug fixed.** Shingle tabs were seeded from Python's `hash()`, which changes with every process, so each restart of the render would have laid the roofs slightly differently (a shimmer between runs). Seeds are now fixed to the values of the process that rendered the first frames (read from its memory), so frames already rendered remain valid and all later runs match them. Verified: two fresh processes now give bit-identical frames. The 2400 px stills `hero.png` and `home_wrong.png` were rendered before this with other seeds, so their roof tabs differ from the clips by a pixel or two: use the decoded first/last clip frames as posters, or re-render the two stills (13 min each alone).

### Walk (Dec 22, night)

The placed stop-motion steps read as teleports at full size, so the figure now walks: stride and bob follow distance travelled (no foot slide), real motion blur, toolbox and ladder carried in and out. He enters and leaves hidden behind the van, so nothing pops. `04_door` is 48 frames longer and `06_carin` 72 (18 of them so the car takes its turn slowly, see `car_drive`); film length 29.1 s before page holds. A separate phase clock keeps every other clip's frames exactly as they were.

### Choices I made, and why (owner asked that look-and-timing calls be settled here)

- **Beats of 1 to 3.5 s, each ending on a still hold.** Guidance for short product films puts a scene at one to six seconds and says to let an action finish before cutting; pacing notes for motion work stress a *stable* interval after a change settles (about half a second) so the result registers. So every fix is: about 0.5 s glide in, 0.6 s cure, 0.4 s hold.
- **Quick fixes get a gentle push-in (1.5 s each), not a wide patch.** On the wide view heater, fan and AC changed only a few pixels at phone size. The camera now drifts from one cure to the next on the same side of the house (no swings, no cuts), about 2.4x closer than W, then pulls back for the finale. 1.5 s rather than 1.3 s buys the hold.
- **Lead story stays in one fixed frame (G).** Van, figure, door and car all play in a locked shot so the page's cards can sit still beside it and the eye follows the action, not the camera.
- **Figure is placed, stop-motion style, in three steps each way.** A walk cycle on a 140 px figure would look worse than honest stop-motion; steps are 0.33 s apart so it reads as movement, not a pop.
- **Car is not in the opening picture.** It arrives after the repair. This keeps the street in front of the gate clear (the page's gate cut-out needs it) and gives the ending its own small event.
- **Dark living room** is made with an unseen neutral filter over that room's open side, so the room really depends on its lamps; it lifts away during the finale.
- **30 fps, eased with smootherstep (zero speed and zero acceleration at both ends), real motion blur on camera and movers.** Nothing starts or stops abruptly.
- **Heat haze and lamp bloom in finishing**, soft rounded edge into the exact page colour on close views, thin edge on W.

Animatic: `web/animatic/NN_name.mp4` (480x320, 15 fps, same names as the finals, posters beside them) and `web/animatic/story_animatic.mp4` (all joined, stuck loop x4).
Honest notes: the car and van wheels do not turn or steer; the figure does not walk.
The first frame of `01_pushin` is `home_wrong`; the last of `12_finale` is `hero.png` (same camera, pixel-registered).

Bottom of frame: in G the van and street sit in the bottom 35%; the figure, door, ladder and toolbox are all above y 70%. In W nothing but street is in the bottom 14%.

**Tap**: `spots.json` gives each problem's rectangle on W, so the page can lay "fixed" cut-outs on `home_wrong` in any order and zoom to the close-up stills (`<scene>_broken/fixed`).

## Commands (resumable: every frame is a file; finished frames are skipped; safe to kill and re-run)

```
cd /tmp/claude-0/s/471770139541/scratchpad/hero4/src
nohup nice -n 3 python3 -u story.py --res 1200x800 --spp 28 > ../wip/story_final.log 2>&1 &    # the long render -> ../frames_story/<clip>/NNNN.png
python3 story.py --res 1200x800 --spp 28 --dry                                                  # what is left
python3 encode_story.py                                                                        # -> ../web/story/NN_name.mp4 (1200x800), NN_name.m.mp4 (800x534), .webm, posters
python3 story.py --animatic && python3 encode_story.py --animatic                              # the rough cut again
```
Add `--clips 03_van,05_repair` to do some clips first, `--full` to disable render borders (slower, simplest).

## Formats (honest support)

- **MP4 H.264 High@4.0, 8-bit 4:2:0, 30 fps, key frame first and every 15 frames, no audio, faststart.** Hardware-decoded on effectively
  every phone and computer. Serve this to everyone.
- **WebM VP9** as a smaller alternative (Chrome, Edge, Firefox, Android; recent Safari plays it but iPhones decode VP9 in software, so list MP4 first for Safari).
- **AV1**: not shipped by default. Decoders exist in Chrome/Firefox/Edge, but hardware AV1 on phones is still limited (iPhone 15 Pro and newer, recent Android flagships);
  for a no-lag hero the saving is not worth the risk. `encode.py` can add it later.
- **No transparent video** (HEVC-alpha is Safari only, VP9-alpha is Chrome only). The ground is the page colour instead, see above.
- This sandbox's ffmpeg forces a faster x264 preset, so sizes measured here run about a quarter larger than a normal `veryslow` encode.

## Byte budgets

Hero still 130 KB desktop / 90 KB phone. First clip 400 KB. Camera moves 300 KB; patch clips 100 to 260 KB.
Everything, for a visitor who watches the whole story and opens all six close-ups: about 4.1 MB desktop (800x640), about 2.8 MB phone (640x512), one codec.
Story alone about 2.1 MB desktop. Nothing but the hero still loads before interaction or the story start.

## Timing plan (measured here: 960x640 at 48 samples = 135 s; 2400x1600 at 48 = 13 min; machine shared)

A final frame at 960x640, 28 samples is about 85 s. Whole frames: 01, 04, 06, 07, 08 to 11, 14, 12, 13 = about 560. Border patches: 02, 03, 05 = about 75 frame-equivalents. Plates: 3.

| Story master | Hours alone | Hours while the machine is shared |
|---|---|---|
| 960x640 | 16.5 | 21 |
| 1200x800 (running now) | 25 | about 24 to 32; measured so far 123 s a whole frame, about 700 frame-equivalents |

**What I would sign off for a stage about 860 px wide:** 960x640 on a normal screen (it is already larger than the stage). On a high-density screen the stage is 1720 device pixels;
960 is then scaled 1.8x and looks soft next to the 2400 px stills, 1200x800 is scaled 1.43x and holds. So: **render the master once at 1200x800**, serve 1200x800 to high-density desktops,
960x640 (scaled from the same frames) to normal desktops and 800x534 to phones. If the extra 8 to 10 hours are not wanted, 960x640 is acceptable, not ideal.

Tap close-up clips for five scenes (broken loop, fix, running loop) need `anim.py` ported to the story world: 1 h of work + about 3 h render at 960x640.

REQUESTS.md, priced: (1) `spots.json` done (`stills/raw/spots.json`). (2) ten more close-ups at 1600x1067: 1.2 h, plus 0.5 h to make fan, AC and heater differ more (the garage pair is done at 1600x1067).
(3) `home_wrong` at 2400x1600, no car on the street, registered with `hero.png`: done. (4) `story_stuck` 8 min. (5) two story stills at 1600x1067: 15 min.
(6) `dusk` 45 min. (7) `page_business` and (8) `page_how`: 25 min each. (9) `page_privacy`: the model has no front door (that side is cut away), so either the side window with a drawn curtain and the mailbox, 30 min, or 1.5 h to build a porch and door.
(10) `heater_work` 30 min. (11) `timbers.mp4`: 2 h build + 40 min render. `14_fix_gate` is in the story. Clip sizes 1200x800 and 800x534: yes, from the 1200x800 master.

## Final art pass (Dec 22, evening)

Added, all in `src/`: an evergreen side-entry door on the garage wall with stoop, mat, lamp and boots; a driveway basketball hoop and ball; a flower box under the side window;
mowing stripes on healthy lawn and a second layer of longer tufts; wheels that turn, with hub holes, blank plates and wipers; a figure that strides between its placed steps and looks up at the work;
a utility-room ornament; the island mark toned to the cabinet colour. Fixed: motion blur was not being applied (Blender 5 changed how keyframes are stored), so camera moves, the van, the fan and the AC now blur properly;
the AC heat plume no longer bends the window beside it; a hidden van no longer leaves its wheels behind. Measured cost, same machine and moment, three frames at 1200x800: 64.2/56.7/95.1 s before, 67.2/57.3/93.0 s after (+0.5%).

New stills (jobs in `wip/stills2.jobs` and `wip/pairs.jobs`, run with `python3 -u stage.py --jobs "$(cat ../wip/stills2.jobs)"` from `src/`, then `python3 finish_stills.py`):
`yard_broken/fixed` (only the lawn and flowers differ), `clean_broken/fixed` (kitchen), `page_privacy` (blank card on the island), `dusk` (evening, no ground: use the RGBA `dusk.png`, not `dusk_page.png`), `page_business` (van at the open garage, ladder and toolbox, no figure).
Run stills only when the long render is not running: two renders together exceed the memory limit.

## Ownership marks (Dec 22)

The Laftly joint is built into the home as ornament, inlay, paving and two framed prints (`src/marks.py`); the fence and roof also carry a recorded pattern.
The exact list is private, in `MARKS.md` beside this file: do not copy it into the site. Nothing is on the van, the figure or their tools. Render cost: none measurable.
Because these appear in every view, all story frames rendered before this change were moved to `frames_story_old/`, and the stills in `stills/raw` (hero, home_wrong, story and close-ups) predate the marks and need one more render to match the clips.

## Close-up pairs: pending (memory)

Only `fan_broken.png` is done at 1600x1067 in the story world. A second render beside the long one was killed by the 8 GB memory limit (the long render was not harmed), so the rest must wait until the long render is finished or paused:
```
cd /tmp/claude-0/s/471770139541/scratchpad/hero4/src && python3 -u stage.py --jobs "$(cat ../wip/pairs.jobs)" > ../wip/pairs.log 2>&1 && python3 finish_stills.py
```
About 6 min a still alone (ten stills, about an hour). Until then the other nine files in `stills/raw` are the old 800x640 set.

## What still looks fake (own critique)

- The figure is a scale-model person about 50 px tall in shot G. It reads well at that size and does not walk (it is placed, stop-motion style). It will not hold a closer shot.
- The van and car are smooth toy-like forms (no door shut-lines on the car, no interiors).
- Lawn is even flock; trees are leaf cards and look best soft in the background.
- Heat haze and lamp bloom are done in finishing, not in the render.
- Surfaces are clean: no dust, wear or hand-made irregularity, which is the main tell against a real photographed miniature.
