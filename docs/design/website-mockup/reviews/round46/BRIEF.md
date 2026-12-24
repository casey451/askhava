# Judging the Laftly website preview

Laftly: a customer says what needs doing at home, local businesses send quotes, the customer picks one. Free to the customer; businesses pay a flat fee only when picked. National, home services. Not launched: this is a preview, nothing is sent.

## Evidence (all in /tmp/claude-0/s/471770139541/scratchpad/jury)
- `shots/<page>[.es]-<phone|desktop>-NN.png`: one screen at a time, scrolling down. Pages: index (home), how-it-works, business, about. The phone view matters most.
- `<page>.txt`, `<page>.es.txt`: all visible words. `film_lines.txt`: film captions. `film.png`: film frames, one every 3 s.
- Live: http://127.0.0.1:8772/index.html (also how-it-works, business, about; `.es.html` for Spanish). Python Playwright with Chromium is installed.
- Source (READ ONLY): ../site3/build/src. Screenshots taken while the film plays show a passing frame; that is not a flaw.

## Settled by the owner (don't reopen; judge how well they are done)
- Useful first; the film is an add-on. Home page is for customers only; business information has its own page.
- Phone first. Each part of the home page fills about one phone screen. First screen is film, question box, ZIP, Get quotes.
- Slogan "Good work starts with a good fit." The stop-motion house film and its characters. No person's name on About.
- No "homeowner" in customer words (renters use it too). No "example" or "mock-up" labels. No words without a purpose.
- The film line "Go by price, timing or reviews." and the exclamation mark at the film's end are his.
- The picked business gets first name, address and a PRIVATE LINE. It never sees the customer's phone number.
- Help, Terms, Privacy, Accessibility say "Coming soon" on purpose.

## Facts copy must stay true to
Free to the customer. Quote window 24 hours. Businesses pay an introduction fee by job size ($25 / $75 / $199), only when picked. Never say commission, vetted, best, or rank businesses. Laftly is not a contractor. Not for emergencies. No invented reviews, numbers of customers, or guarantees.

## How to judge
Be a demanding, honest expert, not a cheerleader. Look at the pictures, not only the words. Judge only your own field. Do not edit any file outside your own scratch folder and do not start other agents.

## Report format (under 700 words)
1. Score out of 10 for your field, and one line on why it isn't higher.
2. The 3 things that work and must not be lost (short).
3. Findings, worst first, 10 at most. Each: page and screen; what is wrong; who it hurts and how; the exact fix (exact new words, sizes, colors or order); severity (must fix / should fix / nice to have). Only findings you checked in the evidence. Say so if you have fewer.
4. Anything outside your field worth a line.
