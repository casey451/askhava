# Audit C: UI and copy (helper, 2026-12-10, local only, nothing committed or pushed)

Tree: detached worktree `/tmp/claude-0/wt-auditC` at origin/main `215005f`. Env as `docs/handoff/drafts/T533-REPRO3/NOTES.md`
(Postgres 16 trust, `CARGO_TARGET_DIR=/tmp/claude-0/target`, `cargo build -j 2 -p askhava-server --bins --features askhava-core/test-control`,
`npm ci && npm run build`, stripe-mock 12111, pre-installed chrome-headless-shell). Note: `pgsetup.sh` applies the migrations by psql, and
`tests/e2e/webserver.ts` then fails `server migrate` with `Migration(20)`; an empty `askhava_ci` database (roles only) works.

Method: an untracked scratch spec (`zz_auditc_shots.spec.ts`, copied below) seeds every state in `STATES_TO_CHECK` (`tests/a11y/fixtures.ts`,
the same list `axe_all_pages` uses) and saves a full-page PNG at 390x844 and 1440x900, deviceScaleFactor 1. Run: **96 states, 192 shots, all
OK** (1.0 min). Shots in `shots/` (64-colour PNG, 17 MB), index in `shots/index.tsv`. I read about 30 of them (home, request, quote page,
business home, confirm, job page, billing, sign-in, sign-up, owner home/settings/money/audit log, terms, business page, 404, homeowner
portal, feedback, help, Spanish home); the rest were captured, not reviewed. Every copy string below was grepped in `app/`, `tests/`,
`docs/spec/`, `docs/copy/`. `scripts/check_ai_smell.py` 0 hits, `scripts/check_copy.py` 0 problems (run on this tree).

**Not run:** any test after a proposed change (nothing was changed); axe; the pick review/`?choose=1`, Confirm success, receipt and the
chat's later steps (no state in `STATES_TO_CHECK`); a quote card with business name, price and links (every quote-page state is seeded
without card lines, so cards show only "Quote #n", the ranking line and "In their words": the real card layout was **not seen**);
emails and texts.

Classes: **CSS** = `app/site/static/site.css` only. **Tmpl** = template markup/class only, no visible words change. **Unpinned** = copy no
test or spec ID fixes (may still need `docs/copy/site-copy.md` and a `docs/decisions.md` line). **Pinned** = a test reads the string
(changing it needs a spec change logged first, CLAUDE.md rule 6). **Spec** = a requirement fixes the words: never change in a build task;
listed for Casey/plan.

Budget: site.css is 48,078 B as written (limit 60 KB) and 12,715 B gzipped (limit 25 KB), so the CSS items fit.

## Shared chrome (every page)

| # | Where | Seen | Proposal | Class |
|---|---|---|---|---|
| S1 | `site.css:216` `.skip-link` | "Skip to main content" sits visible above the header on every page, a whole row (also flagged in `UI-REVIEW/UI-REVIEW.md.txt` item 1, never applied). DESIGN_SPEC :147's 390x844 photo top of 61 px assumes it is hidden. | Hide until focus: `.skip-link:not(:focus) { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }` and on focus `min-height: 44px`. Run `page_structure`, `header_nav`, `design_tokens`, `home_first_screen` (photo top only moves up). | CSS |
| S2 | `site.css:295-300`, `:856`, `:678` | `main`'s 56/96 px bottom padding falls after the footer (the footer is inside `main`, D-3994), leaving a bare ivory strip under it; on `/request` and the 404 the footer touches the last card/paragraph with no gap. | `main:has(> .site-footer) { padding-bottom: 0; }` and `main > * + .site-footer { margin-top: 56px; }` (96 px from 1024). Full-bleed footer band is optional and riskier (`100vw` vs scrollbar; reflow test). | CSS |
| S3 | `site_layout.html:22-24` | Footer shows the mark alone; DESIGN_SPEC :117 says "the mark and wordmark" (`.footer-brand` exists in CSS, `:680`, unused). | Put the mark and the brand name in a `.footer-brand` line (name from `brand()`, as the header). | Tmpl |
| S4 | `base.html:57` | Spanish pages still show only "Español" in the header; no link back to English. | Add an "English" link (`lang="en" hreflang="en"`) on `lang="es"` pages; `header_nav.spec.ts:36-41` accepts `lang="en"` for any name but "Español". | Tmpl (new word "English") |

## Homeowner pages

| # | Where | Current | Proposal | Class |
|---|---|---|---|---|
| H1 | `request.html:44-51` | English visitor's first screen: heading "How we'll text you", then the **Spanish** consent with "Borrador en español, pendiente de revisión por un hablante nativo." in bold, then the English consent. Reads like an unfinished build. | Casey/plan: English page shows English first and the Spanish draft after it (or only on `/es`); the draft note stays wherever the Spanish text is (TXT-003). | Spec (TXT-003, CON-025, WEB-014; template comment says Spanish sits above by design) |
| H2 | `request.html:46` h1 | "What needs fixing? We reply here." (rhetorical opener; the home box says "What needs doing?" and the field says "What job do you need done?": three wordings of one question in two screens) | "Tell us what needs doing." (25 chars, shorter than D-5770's 33, so `request_first_screen.spec.ts:80` still holds) | Unpinned (D-5770 chose it; log a new decision) |
| H3 | `request.html:92` label | "What job do you need done?" | leave | Pinned: `tests/e2e/web_chat.spec.ts:92,93,213`, `web_chat_errors.spec.ts:57`, `j4.ts:256`, `tests/a11y/j_full_keyboard.spec.ts:225`, `page_states.ts:544` |
| H4 | `home.html:99` fair promise 1 | "Your number stays with us. Businesses see the job, not you. Your number is never shared. Your first name..." (says the number thing twice) | "Businesses see the job, not you. Your number is never shared. Your first name and address go only to the business you pick." | Unpinned for the dropped sentence (edit `docs/copy/site-copy.md:60` too); "Your number is never shared." stays (WORD-007, `tests/docs/test_privacy_policy.py:292,383`, `test_wording_scan.py:473`) |
| H5 | `home.html:106-113` "For businesses" | No fee card; fees are a run-on sentence "$25 for a quote under $500. $75 for..." (DESIGN_SPEC :111 wants the paper fee card with serif amounts) | Reuse `business.html:44`'s `.card.fee-table` markup (same words) in place of the sentence | Tmpl (sentence unpinned; WEB-005 launch line `test_check_copy_templates.py:14`, `site_pages.spec.ts:35` stays) |
| H6 | `home.html:108` | "Quote for free. Pay only if a homeowner picks you." DESIGN_SPEC :111 (BIZ-030): headings say "Pay only when you confirm a pick", never "if a homeowner picks you" | "Quote for free. Pay only when you confirm a pick." | Unpinned (also `docs/copy/site-copy.md:69`; log the DESIGN_SPEC vs site-copy conflict) |
| H7 | `home.html:132`, `help.html:15` | 911 note has no heading; DESIGN_SPEC :115 asks for "In an emergency, call 911" in `alert`, DM Sans 700 18 px | Add `<h2 class="note-911-title">In an emergency, call 911</h2>` (or `<p>` if heading order objects) above the fixed WEB-022/WEB-008 text, which stays word for word | Unpinned (new line, from DESIGN_SPEC) |
| H8 | `not_found.html:9` | "That link may be old, so use the links at the top to go home or to Help." and no link in the body (DESIGN_SPEC :98: "links to home and help") | "That link may be old or mistyped. Go to the [home page](/) or [Help](/help)." | Pinned: `tests/e2e/not_found.spec.ts:34`, `docs/copy/site-copy.md:97` (the `/b`, owner and confirm 404s in `app/server/src/*` share the heading only) |
| H9 | `quote_page.html:80-81` | heading "Quote #2 (no longer available)" + body "No longer available, so it can't be picked." | body: "The business took this quote back, so it can't be picked." or drop the body | Pinned: `tests/integration/tests/quote_page.rs:131,133`, `tests/a11y/page_states.ts:140` |
| H10 | `quote_page.html:54` and each card | "Every eligible quote shown, in the order received." (fragment, "eligible"); the ranking line repeats on every card | leave | Spec: WORD-005 (`docs/spec/wording.md:9`), PICK-041 |
| H11 | `/h` (`homeowner_home.html`) | "Delete my data" is a filled primary button, same weight as "Turn texts off" | `class="button-quiet"` on the delete button (it leads to a code step, not deletion) | Tmpl |
| H12 | feedback, check-in, sign-ins | first field label sits 20+ px lower than the card's padding (see S/P1); checkbox label wraps under the box | P1, P6 | CSS |

## Business portal

| # | Where | Current | Proposal | Class |
|---|---|---|---|---|
| B1 | `site.css:989` | Every portal form card has an empty band at the top: the hidden CSRF input is `:first-child`, so the first visible `<p>` keeps its margin (sign-in, Confirm "Card", feedback, links form) | `... > :nth-child(1 of :not(input[type="hidden"])) { margin-top: 0; }` beside the existing rule | CSS (P1) |
| B2 | `site.css:350-362`, `:1000` | Inputs outside the three sign-ins are ~160 px wide and sit inline after long labels (sign-up, Google/Yelp links, money month, Confirm card field) | Generalize `:1000`: `:where(main:not(:has(.site-footer)) form) :is(input:not([type="checkbox"], [type="radio"], [type="hidden"]), select, textarea) { display: block; width: 100%; margin-top: 6px; }` | CSS (P2) |
| B3 | `site.css:995-997` | Fact lists (`dl`: "Your numbers this month", billing totals, owner money) stack label over value, 11 rows tall; `dt` has +0.05em tracking without capitals, which looks like a spacing bug | From 768 px: `dl { display: grid; grid-template-columns: 1fr auto; column-gap: 24px; }`, `dd { text-align: right; margin: 0; }`, rule on both cells; drop `letter-spacing` on `dt` | CSS (P3) |
| B4 | job page (`business_actions.html`, `/b/jobs/{j}`) | Four "Not a fit" reasons are filled primary buttons with list bullets; the page's real action "Send a quote" is a plain text link at the bottom; the job card is one bullet | "Send a quote" as `class="button"`; reasons as `button-quiet` in a list without bullets (CSS: `ul:has(> li > button) { list-style: none; padding: 0; }`); job card list as a paper card | Tmpl + CSS |
| B5 | Confirm page 390 | "Confirm and pay $25" is half width inside the card (DESIGN_SPEC :105: full width inside cards) | `@media (max-width: 767px)` portal form buttons `width: 100%` (as `:1003` already does for sign-in) | CSS |
| B6 | `business_portal.rs:405`, `consent.rs:438` | "calling on an Laftly masked number" (rename leftover, a/an) | "a Laftly masked number" | Spec: BIZ-046 (`docs/spec/businesses.md:50`); pinned `tests/integration/tests/business_consent.rs:395` |
| B7 | `business_home.html:34-35` | "If you asked us to look again at a homeowner's feedback, one of us reads it and replies, oldest first." / "If you asked about a charge, one of us reads it and replies, oldest first." | "We answer feedback reviews oldest first." / "We answer charge questions oldest first." (keep the ids; the away branch `:32-33` is pinned by `tests/integration/tests/away_setting.rs:85-86` and unchanged) | Unpinned |
| B8 | `business_home.html:52` | Heading "This inbox is shared" over "Your job email inbox isn't marked shared" | leave or rename the heading only after a decision | Spec: SEC-027 names the mark; `confirm_route.rs:1048` reads it on Confirm |
| B9 | `business.html:17,112` | Page's main action "Sign up free" is a plain link | `class="button"` | Tmpl (no test reads it) |
| B10 | `business.html:13` h1 | "Get Havasu job requests. Pay only when a homeowner picks you." | "Get Havasu job requests. Pay only when you confirm a pick." (DESIGN_SPEC :111) | Unpinned |
| B11 | `business.html:27-38` | 12 bullets; the fee is said three times ("Pay only when you confirm a pick: $25 / $75 / $199", "You pay one fixed fee when you confirm a pick...", "It's a fixed introduction fee, never a share...") and "$25 / $75 / $199" vs "$25, $75 or $199" | Plan: fold BIZ-030's summary into fewer lines | Spec: BIZ-030 (`data-fixed`; `tests/docs/test_terms_clauses.py:415`, `signup_screens.rs:363`, `test_introduction_fee_wording.py`) |
| B12 | sign-up | "(Open now)" after every trade; "Someone else filling this in? ... or forward the text." right under "We don't text or call businesses." | leave | Pinned `signup_screens.rs:411`; Spec BIZ-024 |
| B13 | `confirm_pay.rs:210` | "The price gets set on site, so the fee goes by this trade's usual visit fee: the small job." | "The price is set on site, so the fee is this trade's visit fee." | Pinned `app/portals/src/confirm_pay.rs:2473` |
| B14 | `site.css:991` fieldset | Fieldset inside a paper card draws a second rounded box with a notched legend (sign-up, email times) | Style `legend` as the 16 px bold label (`font-weight: 700; padding: 0 4px`); keeping the inner box is T611's choice | CSS (low) |

## Owner portal

| # | Where | Current | Proposal | Class |
|---|---|---|---|---|
| O1 | `site.css:395` | Audit log at 390: `overflow-wrap: anywhere` on the table region breaks every word letter by letter ("W/he/n", "Sy/st/e/m") instead of scrolling | `[role="region"][tabindex="0"] th { white-space: nowrap; } [role="region"][tabindex="0"] :is(th, td) { overflow-wrap: break-word; }` and `table { min-width: max-content; }` inside the region only; run `reflow_spacing.spec.ts` (scroll is allowed inside the region) and check the business fee table | CSS |
| O2 | `owner_home.html:45` | "Car, truck and rv detailing is running." (`|capitalize` lowercases the rest; the button says "RV") | capitalize the first letter only (small filter or label from Rust) | Unpinned (`tests/e2e/j3.ts:194` reads only "is running.") |
| O3 | owner home, owner settings | ~40 status lines each with an inline filled primary button and a bullet, ragged right | `ul:has(> li form)` no bullets, ruled 48 px rows, `display: flex; justify-content: space-between; align-items: center`, buttons in the quiet style | CSS |
| O4 | all portals | Signed-in pages carry the marketing nav (How it works, What we cover, For businesses) and no portal nav; owner home is four loose links | Plan item (IA change), not a small task | not classed |

## Public and legal

| # | Where | Current | Proposal | Class |
|---|---|---|---|---|
| L1 | `docs/legal/homeowner-terms.md:2`, `privacy-policy.md:2` | "Version 0.7 (draft, texting opt-in, D-5278)" shows an internal decision ID to the public | Drop the D-number from the shown version line at the next version bump | Spec/legal (TERMS-016 versioned records, `scripts/check_legal_docs.py`) |
| L2 | every legal page | "Draft prepared with AI research; not reviewed by a lawyer." | leave until lawyer review | Spec TERMS-028; pinned `legal_pages.spec.ts:30`, `test_check_legal_docs.py:69` |
| L3 | `help.html` | "Is Laftly part of a local business with Hava in its name?" (EN and ES) | leave | Spec (`docs/spec/website.md`) |
| L4 | legal and business pages | Long legal column reads well; business page fee table is the best-designed block on the site | none | n/a |

## Errors

| # | Where | Current | Proposal | Class |
|---|---|---|---|---|
| E1 | 404 | see H8 and S2 | | |
| E2 | bare 401/422 HTML (`UI-REVIEW` "Bare 401 responses"; T533 repro saw them) | unstyled | not captured here (no state); plan item | not run |

## Ranked top 15 (impact for Casey's "doesn't look AI-made" ask, then safety)

1. **H1** Spanish draft note first on the English request page (spec/decision; Casey).
2. **S1** skip link visible on every page (CSS).
3. **B1** empty band at the top of every portal form card (CSS).
4. **B2** narrow inline inputs across sign-up and portal forms (CSS).
5. **B4** job page: four primary "not a fit" buttons, "Send a quote" as a text link (Tmpl + CSS).
6. **O1** audit log table broken letter by letter at 390 (CSS).
7. **B6** "an Laftly masked number" grammar in portal and welcome mail (spec BIZ-046 change first).
8. **S2** ivory strip under the footer, footer touching content on /request and 404 (CSS).
9. **H5** home business section lacks the fee card; reuse the business page's (Tmpl).
10. **B3** fact lists as two columns, drop the odd tracking (CSS).
11. **O3** owner switch lists: no bullets, ruled rows, quiet buttons (CSS).
12. **H4** home promise repeats "your number" (unpinned; site-copy edit).
13. **H6/B10** "Pay only if a homeowner picks you" vs DESIGN_SPEC/BIZ-030 "when you confirm a pick" (unpinned).
14. **H8** 404 with no links, "use the links at the top" (pinned; spec-logged test change).
15. **O2** "rv" from `|capitalize` (unpinned, tiny).

Counts (one class per row; n/a, not-run and O4 left out): CSS-only 10 (S1, S2, B1, B2, B3, B5, B14, O1, O3, H12), template-only 6
(S3, S4, H5, H11, B4, B9; B4 also has a CSS half), unpinned copy 7 (H2, H4, H6, H7, B7, B10, O2), pinned 5 (H3, H8, H9, B12, B13),
spec-fixed 8 (H1, H10, B6, B8, B11, L1, L2, L3; B12's second line is BIZ-024 too).

## Task split

- **Styling task** owns `app/site/static/site.css` only (S1, S2, B1, B2, B3, B5, B14, O1, O3, H12's checkbox grid:
  `p:has(> input[type="checkbox"]:first-child) { display: grid; grid-template-columns: 24px 1fr; gap: 12px; align-items: start; }`),
  plus `docs/architecture.md`/`docs/decisions.md` lines. Must run the Ally project (`axe_all_pages`, `design_tokens`, `reflow_spacing`,
  `targets_contrast`, `header_nav`, `page_structure`, `polish_screens`, `forced_colors`) and `tests/e2e/home_first_screen.spec.ts`.
- **Template task** owns `app/site/templates/site_layout.html`, `base.html`, `home.html`, `business.html`,
  `app/portals/templates/business_actions.html`, `homeowner_home.html` (S3, S4, H5, H11, B4 markup, B9).
- **Copy task (unpinned)** owns `app/site/templates/home.html`, `business.html`, `request.html`, `app/portals/templates/business_home.html`,
  `owner_home.html`, `docs/copy/site-copy.md` (H2, H4, H6, H7, B7, B10, O2) with the copy panel and cold read.
- **Pinned and spec items** need a plan/spec change logged first (H8, H9, B6, B13, B12) or Casey (H1, L1, B11).

## Scratch spec used (untracked, `tests/a11y/zz_auditc_shots.spec.ts` plus a `local.config.ts` that sets `launchOptions.executablePath`)

```ts
import { writeFileSync, appendFileSync } from "node:fs";
import { STATES_TO_CHECK, open, test, type PageState } from "./fixtures";
const OUT = "/tmp/claude-0/auditC-shots";
function slug(s: PageState): string {
  return `${s.route}-${s.name}`.replace(/[^a-z0-9]+/gi, "-").replace(/^-|-$/g, "").toLowerCase().slice(0, 90);
}
writeFileSync(`${OUT}/index.tsv`, "");
for (const state of STATES_TO_CHECK) {
  test(`shot ${state.route} ${state.name}`, async ({ page, pageUrl }) => {
    test.setTimeout(90_000);
    const url = pageUrl(state);
    for (const width of [390, 1440]) {
      await open(page, url, width, width === 390 ? 844 : 900, state.status);
      await page.evaluate(async () => { await document.fonts.ready; await Promise.all(document.getAnimations().map((a) => a.finished.catch(() => undefined))); });
      const f = `${slug(state)}-${String(width)}.png`;
      await page.screenshot({ path: `${OUT}/${f}`, fullPage: true });
      appendFileSync(`${OUT}/index.tsv`, `OK\t${state.route}\t${state.name}\t${f}\n`);
    }
  });
}
```
Run: `DATABASE_URL=postgres://askhava_ci@127.0.0.1:5432/askhava_ci npx playwright test --config tests/a11y/local.config.ts tests/a11y/zz_auditc_shots.spec.ts`.
