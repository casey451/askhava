# Laftly website and film: start here (December 26, 2026)

Casey is not an engineer. Final message of each turn: plain, short, Arizona times. Merges are pre-approved. Read this, then the file a task needs.

**Newest work (December 27): [the-hat/](the-hat/README.md)**, the finished film "The Hat", its 30-second ad and the new site preview. The film replaces v20. The preview is the proposed new design; ask Casey before building it into the app. The app and laftly.com have not been changed.

## What is where
| Thing | Where |
|---|---|
| Mock-up site (approved Dec 24 as the new UI), English and Spanish | `site/`; words in `site/build/src/copy.py`, build with `python3 build.py` in `site/build` |
| Film v20 (51 s) and everything to change it | `house/film/`; `sh restore.sh /new/folder`, then `edit.py` (full film) and `web.py` (site versions). Tested Dec 26: identical frames |
| Film shots, captions, sound | `shots.json` (order, trims, volumes, the porch text message); captions and their times in `tools/r39.py` AND on the page (`site/build/src/home.js`, `copy.py` film.c1-c14) |
| Coming soon page with password | `gate/`; `build.py <folder> <base path>` needs a file `gate/password` (ask Casey; never commit it) |
| Online now | https://casey451.github.io/askhava/ (branch `website-preview`), encrypted, password with Casey |
| Ready for laftly.com | branch `website-live` (base `/`, CNAME). Rebuild BOTH branches after any site change |
| Real app, new design | branch `claude/new-website`, one WIP commit; `port/` holds the converters |

## Standing direction from Casey
- Useful first, film an add-on. Home page for customers only; business information on its own page. Phone layout matters most; one phone screen per part. No wasted words, no dead space, no "example" or "mock-up" labels, no "homeowner" in customer copy, no person's name on About, not tied to one town.
- Typing Spanish turns the page Spanish. ZIP is asked on the first screen.
- Film: faceless wooden figures, no pop-up bubbles narrating the picture; one line at the bottom. Porch message is a real text bubble.
- Garage doors are treated like any other service, with no rule of their own. PR 2398 was closed for that reason; do not reopen it.
- laftly.com changes only when he says so. Never create accounts or enter passwords for him.

## Open work
1. Film: done December 27, see [the-hat/](the-hat/README.md). Left: `the-hat/reviews/`, "Before it goes public".
2. laftly.com live: he signs in at GoDaddy; A records @ to 185.199.108.153, .109.153, .110.153, .111.153; www CNAME casey451.github.io; then `gate/golive.sh`.
3. New design into the app (`app/site`). Done: templates, styles and pictures converted. Not done: Rust wiring, the page script (put it in `app/portals/static/`, which compiles TypeScript), video with byte ranges for iPhone, ZIP carried into the chat, tests, plan-lock and decision entry (rule changes in `site/RULE_CHANGE.md`; WEB-030 bans scripts today). Merge `main` first: PR 2414 changed the same pages.
4. Before launch: native Spanish reader, real iPhone and Android, lawyer list, Help page.

## Traps
- Runway: price with `estimate_cost` using the exact arguments. `model: auto` with `durationPickedBy: assistant` turned a 5 s clip into 10 s and doubled the charge; name the model and length, and re-price. About 119 credits were left on Dec 24.
- The mock-up's pages load only the CSS part they name (`/*@part*/` in `site.css`).
- `site/index.html` is the plain page; the private preview's copy has a wrapper. Publish the plain one.
- Judges' scores, Dec 24: content 9.7, film words 9.7, Spanish 9.7, copy 9.65, design 9.55, first-time customer 9.5, truth/legal 9.4, accessibility 9.4, business 9.1, film 9.0 (before the two new shots).
