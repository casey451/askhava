# Design spec: history moved out

Moved verbatim from `docs/design/DESIGN_SPEC.md` on December 16, 2026, when that file was cut to its current rules. History: not kept current; the rules are in `docs/design/DESIGN_SPEC.md` and the wording in `docs/spec/`.

## Lines shortened in place (line numbers as of that day)

Line 3:

**Status:** chosen by Casey, November 12, 2026 ("This is a guide. You can make it better."), decision D-3331, which supersedes D-451 (Plaster and brass). The product was called "Ask Hava"; Casey renamed it Laftly on November 12, 2026, and a design pass the same day took V6 further (section 11). Every page, portal screen and email follows this file (WEB-027). Wording, rules and numbers still come only from `docs/spec/` and `docs/copy/site-copy.md`; this file decides how things look. WEB-001, WEB-027, TD-WEB-11 and the site tasks T101, T166 and T216 point here (D-3331); section 10 maps each old Plaster-and-brass term to its V6 rule.

Line 103:

- **Service ZIP (location):** the home page has no ZIP field and no location control. ZIP is asked only inside the chat, at intake step 4 after the consent and 18+ screen (INT-049, CON-025), and an unknown or out-of-area ZIP is handled there (INT-022). Nothing is looked up from the IP address or the browser's location, and no wording suggests a place was detected ("Near Havasu?" is not used). The kicker above the headline names the market in plain text ("Lake Havasu City, Arizona") and is not a control.

Line 112:

- **Business notice line (WEB-024):** the fee card's last line follows the business-texting switch (TXT-035): while it is off, "Job requests and picks come by email. We don't text or call businesses."; while it is on, "Choose how you get job requests and picks: email, text or both. Laftly never calls you with a recording." The template reads the switch; neither line is typed into a page.

## Sections 10 and 11 as they stood

## 10. From Plaster and brass to V6

| Plaster and brass (D-451) | V6 (D-3331) |
|---|---|
| wall (`#232322` plaster) | page (`canvas`) |
| paper (`#F3ECE0` card stock) | card (`surface`) |
| brass button, rules, focus | `evergreen` button; `line` rules; `focus` ring |
| `brass-text` kicker, links on the wall | `evergreen` kicker and links |
| alert on a dark panel | 911 note on `surface` with an `alert` border |
| Cormorant Garamond | Gelasio |
| the niche holding an example card | the hero photo; the example card moves below the fold |
| test values: lightest plaster patch, darkest brass pixel | the flat tokens in section 2 (no texture to sample) |

The plaster, brass and paper textures and the Cormorant Garamond files were removed with this change; T216 now covers licensed photography instead (D-3331).

## 11. The Laftly design pass (November 12, 2026, D-3331)

What changed from the first V6 draft, and why:

- **Name and mark:** Laftly throughout; the connected-form mark is redrawn as a vector (`brand/mark.svg`) so it stays sharp at 30 px and on dense screens.
- **Hero:** on desktop the photo is a 640 px arch, which reads as a place, not a template; the headline is larger (64/68) and balanced. On phones the photo height follows the screen, so it is as tall as the first screen allows.
- **ZIP:** the draft's ZIP field beside the button was removed after the independent review: it asked before consent (CON-025) and before intake step 4 (INT-049) and skipped the out-of-area path (INT-022). The chat asks for the ZIP; the home page names the market in plain text.
- **How it works:** large serif numerals and rules in place of small numbers in a list.
- **Cards:** paper (edge plus one soft shadow), 14 px corners, a ruled top row, a 48 px serif price. The example shows two real-shaped cards, not cards nested in a card.
- **Fees:** a single fee card with serif amounts in place of three boxed sentences.
- **Quote page:** a summary card and a ruled list replace five loose paragraphs; two columns on desktop.
- **Footer:** mark, serif tagline, two link columns, 44 px link rows.
- **Controls:** 12 px corners, a defined button edge, hover states on fields; all pairs recomputed (section 2).
