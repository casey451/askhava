# The Hat: film, 30-second ad and new site preview (December 27, 2026)

Saved for safekeeping. Nothing here is live, built or deployed. laftly.com changes only when Casey says so.

| Folder | What it is |
|---|---|
| `film/` | The finished film (58 s) and ad (30 s), each in a phone and a computer shape |
| `site/` | The tap-through preview. Fake data. Open it with `python3 -m http.server` in that folder. `a/film-es.mp4` is the Spanish film |
| `pictures/` | Site pictures: jobs, house by time of day, empty and error pages, link preview |
| `reviews/` | The review board's result, and what is left before launch |
| `film/kit/` | Everything to change the film |

## Changing the film
In `film/kit/cut`: `sh restore.sh`, then
- `python3 mix5.py` makes `full.wav` and `ad.wav`.
- `python3 comp2.py <full|ad> <phone|wide> out.mp4` draws the picture. Add times (`5.2,9`) to get stills only. `ES=1` in front gives Spanish.
- `sh web.sh in.mp4 in.wav 720:766 420 out.mp4` makes the small web copy (`1280:720 640` for the computer shape).

Words are in `mk.py`, look in `ui.css` and `ui.js`, order and timing in `tl4.py` (every cut is on the music's beat; `python3 tl4.py` checks reading time). Needs ffmpeg, Playwright's Chromium, numpy, scipy and the DM Sans font.

## Standing choices
Faceless wooden figures; no real brands or towns; no number of quotes promised; no words about fees where customers see them; English at launch, Spanish switches on when someone types Spanish; no text under the film, tap to pause.
The full-size Runway originals are not here (about 500 MB); they are in the Runway account.
