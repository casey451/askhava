# Laftly build constitution

The principles every task in this build must follow. Written in kit step K1 (`BUILD_BRIEF.md:594`; `sources/02_build_plan/Kit_Plan_Before_Coding.md:29`).

**How to read the pointers.** Every rule ends with its owner: a requirement ID in `docs/spec/`, a section of `BUILD_BRIEF.md` or another named file, which holds the full wording and its source line. A rule no other file holds keeps its source as `path:LINE` (`sources/` is fingerprinted and read-only, `docs/sources.md:3`). This file restates rules; it never creates one. If this file and an owner ever disagree, the owner wins and this file is the bug. The fuller copy with every source line, as of December 16, 2026: `docs/archive/constitution-2026-12-16.md` (history).

---

## 1. Order of authority

- Items 1 to 6 (rule zero, the changes file, the v9.3 blueprint, the twin, everything else, and the conflict rule): `docs/sources.md` "Order of authority" (owner); short copy in root `CLAUDE.md` "Order of authority"; how the order changes: `docs/governance.md` section 4.
- **Open questions** are decided by the order of authority (Casey's newest dated words, then the changes file, then v9.3, then other sources). Where all are silent, do what a normal customer or business would expect, unless a named law, a written vendor rule (card processor, text carrier), physical safety, or protecting someone's money or private details forbids it; cite the law or rule, and with no citation make no restriction; between equal options pick the simplest to change later, then the smallest in scope, and never one that breaks §2 of the brief. (`BUILD_BRIEF.md:537`)

## 2. Superseded rules (never build the old value)

Full table: `docs/sources.md` "Superseded rules" (owner), with the rows set by a later decision under its "Superseded by decision"; the five most likely to leak back in: root `CLAUDE.md` "Order of authority".

## 3. Casey's guardrails (the rules that can't bend)

Owner: `BUILD_BRIEF.md` §2, rules 1 to 7. Short copy, with the leaked-key and hosting-key facts: root `CLAUDE.md` "Rules that can't bend". Only the runner writes state on `claude/kit-state`, and Casey's answers come only from `owner` issues, never chat elsewhere: `BUILD_BRIEF.md` §7 ("State and lease", "Talking with Casey").

## 4. Honesty rules

Never report anything as done, tested or passing without a tool run here (root `CLAUDE.md` rule 4); only the runner marks done, on the merged head and an equal tree (root `CLAUDE.md` "Working rules"; `BUILD_BRIEF.md` §7 step 8); the runner checks which model ran, and a flaky test is never deleted (`BUILD_BRIEF.md` §7). Also:
- A session saying it finished proves nothing. (`sources/02_build_plan/Build_Plan.md:255`)
- Grok's simulation results are simulated, not real-world; never present them as real-world results. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:104`)
- Legal answers are research-based judgments, not legal advice; say so wherever they appear. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:233`)
- Screen-reader, 200% zoom and Lighthouse checks on the prototype have **not** been run; don't imply they have. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:151`)

## 5. Approval gates and stop points

Owner: `BUILD_BRIEF.md` §16 (the standing instruction, what Claude decides, where decisions go, the stop points 0 to 6 including Gate P and the war-games go, "Finished"), with §6 (account checkpoint, Phase 2 texts to Casey's phone, Stage 0.5, Gate B, Gate C and the first live charge) and §7 (blocking is narrow); short copy: root `CLAUDE.md` "When Claude stops and asks Casey". Gate P also needs `docs/build-readiness.md` READY (`docs/governance.md` section 10). Usage limits (wait for the reset, never pay per use): `BUILD_BRIEF.md` §13. The exact `war games go` reply and adding P0 items by a plan change before T234: T243's goal in `kit/tasks.json`. Two more:
- **Live deploys:** the live service has auto-deploy off and Casey presses Deploy at Gate C. (OPS-022, SEC-003)
- **First real AI key use** is from the Railway test project in Phase 2, never earlier; stand-in AI during the build. (`BUILD_BRIEF.md` §6 Phase 2 step 5; `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:262`)

## 6. Legal gate and licensing (detail: docs/spec/licensing.md, fees.md, terms.md, wording.md)

**The legal gate.** Every item in changes-file §3, §7 and §7.1 is required (`BUILD_BRIEF.md` §10); items marked **gate** must also be cleared before any business signs, any live charge or any real homeowner request. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:155`)

Gate items and other pre-launch requirements:
- **Business consent:** sign-up checkbox with written E-SIGN consent to job-card emails (texts only while business texting is on, TXT-035); no automated-call consent is asked for, as Laftly never calls businesses (D-344, D-477); version and timestamp stored. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:181`)
- **Business setup:** LLC via a commercial registered agent with a Maricopa County address; Lake Havasu City business license (home-occupation if run from home; never publish the home address); USPTO search for "Laftly" in Classes 35 and 42 (D-3347) before brand spending. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:226`–`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:229`, `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:254`)
- **Recruiting:** mostly self-serve from hand-written, disclosed Facebook group posts; a few visits; never texts or calls (BIZ-048, D-456, `docs/decisions.md:620`). D-181's in-person launch-week sign-ups are superseded.
- **Insurance:** later, after the business is fully working (Casey, D-426, `docs/decisions.md:575`), superseding the changes file's "before Gate C" line (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:247`).
- **Sales tax:** fees are tax-included; an 8.6% set-aside until an ADOR private taxpayer ruling is filed, requested after the LLC exists; no TPT license taken only "in case" (D-444, `docs/decisions.md:598`), superseding the changes file's TPT-license line (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:248`).
- **Before launch:** read the ROC website terms; file a commercial-purpose statement if required. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:250`)

**Not a contractor.** Laftly never prices, bids, negotiates, schedules, supervises or guarantees work; refusals are worded as eligibility rules. (WORD-011, WORD-010)

**License rules (per category).**
- Each category stores its license rule (none, ROC class or other state agency); adding or switching off a category is a settings change. (LIC-001, LIC-002)
- ROC classes are checked from the ROC's daily lists plus a live lookup at each pick (**the live lookup is not connected yet**: a pick uses the daily lists today, T943), and the lists are for verification only, never recruiting. (LIC-007, LIC-010)
- License class comes from the state record at sign-up, never typed by the business, except an attested pest-management license. (LIC-006, LIC-047)
- Eligibility is re-checked at the pick and again at Confirm. (PICK-020)
- A misread license page never changes a verified status; a category not confirmed stays off, and the AI never guesses a license class. (LIC-008, AI-017)
- Owner approval never activates a business alone: the identity code is still required, and an unlicensed business also needs a city-license-list name match. (BIZ-003)

**Routing fixed by law.**
- Pest control and pre-emergent or advertised weed control only to Arizona Department of Agriculture licensees; pest control is **never advertised**. (LIC-012, LIC-047, WEB-010; `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:203`)
- Alarms only to Board-certified alarm businesses with an ROC low-voltage class; home inspections only to Board-certified inspectors; septic pumping only to ADEQ-licensed septage haulers. (LIC-013, LIC-015, LIC-016)
- Moves leaving Arizona refused; home watch and turnover cleaning never include rent collection, tenant-finding or leasing; junk removal on for bulky items and cleanouts, never weekly trash or dumpsters; garage doors on, to R-60, R-7 and general-class licensees only (D-7629), a handyman only for a plug-in opener swap (D-7732). (LIC-017, LIC-018, LIC-005)

**Handyman** (A.R.S. 32-1121): construction-type quotes under $1,000 total with no permit; no split-job check (D-2407); gas, hardwired smoke alarms, fire sprinklers and permit-type jobs never go to handymen; every card shows "Not a licensed contractor. Only for jobs under $1,000 total with no permit."; each quote certified as the full-job price. (LIC-019 to LIC-025)

**Fees.** A published **introduction fee**: 7% of the chosen quote, $25 minimum, $299 maximum, never called a commission, charged at confirmation, never adjusted to the final bill. (FEE-001, FEE-002, FEE-006, WORD-004)

**Terms.** Homeowners 18 or older, no arbitration clause, no class waiver; accepted only at the pick and logged with time, version and request ID; texting in is the opt-in, and no reply is asked for (D-419, D-420). Business terms state refund triggers exactly as coded (a test checks the reasons and numbers; **one trigger is not connected yet**: the refund when a homeowner cancels before talking to the business is written but nothing calls it, T680), non-discrimination and the card authorization. (TERMS-002, TERMS-001, TERMS-033, CON-004, CON-005, TERMS-005, TERMS-006, TERMS-007)

**Copy and claims** (owners: docs/spec/wording.md and the IDs named):
- "Laftly is not a contractor and does not perform, bid on or supervise work." (WORD-002)
- "Every eligible quote shown, in the order received." "Insurance (business-reported): Yes/No." (WORD-005, WORD-006)
- Never "vetted," "background-checked" or "best"; no rankings; say exactly what's checked. (WORD-003, LIC-026; `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:194`)
- Laftly is not a person: service voice, and a truthful answer when asked. (WORD-008, WORD-009)
- Business-side claims carry a source cited on the page or are dropped. (WORD-012; `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:193`)
- The safety text stays generic and says Laftly is not an emergency service. (INT-004, TERMS-003)
- "Only the business you pick gets your contact info, after it accepts." (WORD-007, PRIV-020)
- License line: "ROC #___ showed Active on the ROC website when we checked on [date]. Check it yourself." (LIC-026)
- Fee, STOP/HELP and privacy lines also in Spanish wherever Spanish copy markets the service. (WORD-013)
- Stripe account description, "Quote-request service for homeowners. The business the homeowner chooses pays an introduction fee." (WORD-015)
- Homeowner terms: the independent-business statement, a warranty disclaimer and liability limited to $100. (TERMS-004)
- A receipt is emailed for every charge, and the charge description names the job number. (FEE-031)

## 7. Privacy (detail: docs/spec/privacy.md, ai.md)

- **Fake data only** in code, tests, fixtures, logs and screenshots; a scanner fails the build on real-looking personal data or keys. (PRIV-019; `BUILD_BRIEF.md` §8)
- **AI and homeowner details:** only to the Claude API (Haiku 5.5): under zero retention once signed, before that only on scrubbed text under AI-008's switch (D-412, D-418); a plain-code scrubber runs before **every** AI call, and the final text gate runs on every card. (AI-001, AI-008, AI-002, CARD-008)
- **Until zero retention is signed:** photos reach cards only after metadata stripping and the on-server check, and never any AI (D-432); without the D-412 switch, plain-code scrubbing, keyword rules and the question bank only. (CARD-013, AI-016, PRIV-014, AI-008)
- The build's Claude plan and the app's zero-retention Console organization are separate accounts. (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:307`)
- The `ai` module never sees unscrubbed text; the weekly AI summary takes counts only. (AI-004, AI-014)
- **Contact vault:** no homeowner contact detail leaves it except on a confirmed, paid pick or a recorded $0 fee decision, and the homeowner's phone goes only to the business she picks, only when she chose phone. (PRIV-005, PICK-018, PICK-022, PICK-023)
- **Privacy policy:** the no-sharing statement, the CalOPPA and CTIA contents and the AI disclosure; never says texting permission is shared, sold or transferred, and says a phone number goes only to the one business the customer picks, when they chose phone. (TERMS-008, TERMS-009, TERMS-010, AI-018)
- **Photos:** optional, location data stripped, none on a card until the homeowner confirms it shows no person (CARD-014, INT-044), not sent to the AI unless needed. (PRIV-013, PRIV-014, CARD-014, AI-016)
- Never collect SSNs, driver's licenses or tax ID images. (PRIV-012)
- Retention and logging: §10 and §9.

## 8. Texting (detail: docs/spec/consent.md, messaging.md, quiet-hours.md)

**Consent**
- The full consent text is the first message to any new number, on every path, except the safety text, the business sign-up reply and the bare-HELP reply (D-008, D-131, D-132). (CON-001)
- The first text carries no fee line; the fee line is in the first-quote text and on the quote page, worded "a set fee of $25 to $199, by quote size", never "small fee". (CON-003)
- Emergencies: the safety text goes **before** the consent text, and a plain keyword list runs before the AI on every message. (CON-001, INT-002, INT-004)
- Only people who contacted us or signed up get texts; never tenants or on-site contacts. (CON-021)
- Business consent by sign-up checkbox (E-SIGN) with version and timestamp. (CON-019)
- Homeowner texts are only about their request: no promotions, no cross-selling. (TXT-008)
- Consent, opt-in wording version, STOP/HELP/START events and message logs: kept 5 years after the last message to a number. (CON-022)

**Opt-out**
- A text that is only an opt-out word (English, incl. "cancel", or Spanish) opts out of all texts at once, with one confirmation that says how to text START. (CON-008, CON-009)
- A message that merely contains "stop" is not an opt-out; a STOP returner who texts again is a new request. (CON-011, CON-015)
- Jobs close only with "CLOSE ####", the quote-page button or a longer cancel-intent message; "cancel" alone never closes a job. (JOB-019, JOB-020, CON-012)

**Quiet hours**
- No non-urgent texts outside 8 a.m.–8 p.m. in the **stricter** of Arizona time and the recipient's area-code zone; the v9.3 9 p.m. start is superseded. (QH-001)
- Allowed at night: urgent safety texts, STOP and HELP replies, pick codes, direct replies within 15 minutes of the person's own text; retries follow the same rules. (QH-004, QH-008)
- Texts held overnight are dropped if the job closed, except the text announcing the close, sent at the next allowed window (D-461). (QH-007)

**Registration and content**
- Register the Twilio campaign only when the full site is live; never "leads," "lead generation," "referral network," "marketplace of providers" or "connect you with"; sample messages are real Laftly texts. (TERMS-014, TERMS-012, TERMS-013)
- Never a second number to get around a suspension; fallback is the status banner, web chat and email (web-and-email mode). (TXT-022, TXT-021)
- Links in texts stay on laftly.com, never a public shortener; plain words, no meaning carried only by emoji, full links. (TXT-006, TXT-005)
- Homeowner job descriptions are screened for carrier-restricted content before a card. (CARD-010)
- No voice call is ever placed to a business: identity codes go by text, email or letter (D-344, D-366). (BIZ-046)
- Every text kind has a Spanish template. (TXT-001)

## 9. Security (OWASP ASVS Level 2; owner: BUILD_BRIEF.md §8, docs/spec/security.md)

- Deny rules block live keys, Railway deploys, force pushes and pushes to `main`, reading `.env*`, credentialed `curl` to live vendors and deleting `claude/kit-state`; gitleaks and the PII scanner fail the build on any hit.
- Test and live are separate Railway projects, live auto-deploy off; the app refuses to start on a live key in test, or the reverse (`BUILD_BRIEF.md` §14).
- Quote page: 128-bit token, no contact details, pick only with a Twilio Verify code; business portal: 15-minute single-use email link plus a new-device code (SEC-004); owner portal: argon2id plus passkey or TOTP, no email-only recovery; secure cookies and CSRF on every form.
- Typed input, Askama autoescape, strict headers, no trackers, self-hosted fonts, rate limits; webhooks signature-verified, idempotent, unverified calls get 403 and are logged.
- AI: scrubbed text in, schema-validated fields out, no tools, nothing executed, no added claims, injection-tested; the quote card shows the business's own wording beside any AI summary. (PICK-003)
- Vault: AES-GCM field encryption, key apart from DB credentials, encrypted backups, audit-logged access; card data never touches our servers (PCI SAQ A).
- Supply chain: committed lock files, cargo-audit, cargo-deny and npm audit on every PR, Dependabot, base image pinned; a new library needs a `docs/decisions.md` entry and cargo-deny (`BUILD_BRIEF.md` §4).
- Sentry without PII; logs carry request IDs, never phone numbers; the incident runbook has Arizona's 45-day breach notice (A.R.S. 18-552); safe mode after 24 hours of an unacknowledged High alert pauses only charges and releases (OPS-001, D-133).
- Architecture invariants: an idempotency key on every outside action, an audit row on every state change, money only through `payments`, and the ledger reconciles to Stripe. (`BUILD_BRIEF.md` §5)

## 10. Retention (decided defaults; owner: BUILD_BRIEF.md §8 retention table, PRIV-007 to PRIV-010)

Homeowner contact details purged 180 days after the job closes, unless a dispute or complaint; job text kept with contact details removed; consent, opt-out and message logs 5 years after the last message to that number; ledger, payment records and the audit log 7 years; photos deleted 30 days after the job closes.

## 11. Accessibility (WCAG 2.2 Level AA; owner: BUILD_BRIEF.md §9, docs/spec/accessibility.md)

- Semantic HTML, one `h1`, landmarks, skip link, `lang` on every page and passage; full keyboard use, visible focus (2.4.11), 24×24 px targets (2.5.8), no dragging.
- Contrast 4.5:1 and 3:1; reflow at 320px and 400% zoom; forms with visible labels, linked error summary, no re-asking (3.3.7), no memory tests (3.3.8).
- Time limits only where security needs them, with a one-step extend; a review step with "Go back" before the pick and the confirm-to-pay (3.3.4); deaf and hard-of-hearing contact choice at the pick; consistent help (3.2.6); accessible emails; a statement page answered within 2 days (A11Y-020).
- axe-core on every page and state at 320, 768 and 1280px, any violation fails `Ally`; keyboard-only journeys; Stripe's frame and VoiceOver checked by hand at Gate B.

## 12. Quality rules (no AI-made mess)

Owner: `BUILD_BRIEF.md` §12 (task scope, code limits, strict checks, no mystery code, one source of truth, revert, the CLAUDE.md limit), §11 (coverage), §4 (the stack) and §7 step 4 (fresh-eyes review and AI smell); short copy: root `CLAUDE.md` "Quality". A red `main` makes fix-main the only task: root `CLAUDE.md` "Working rules" and `docs/governance.md` section 5. Also:
- Mutation tests on `payments`, `catalog` and `licensing`: breaking the 4-month rule or the license filter must turn tests red. (`BUILD_BRIEF.md:472`)
- No module reaches into another's tables. (`BUILD_BRIEF.md:126`)
- Every job status moves only along defined arrows; any other move is refused and logged; every waiting state has a timeout. (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:155`; `BUILD_BRIEF.md:136`)

## 13. Legal holds: never build without a new legal review (fix round 12)

From the AI legal-research memos (Memo 1 Part V.B and R-14, Memo 4 Part F), adopted in fix round 12 (`docs/decisions.md:499`). Changing any of these needs a new logged decision citing a fresh legal review.

1. No payment handling for the work: no escrow, deposits, invoices or Laftly-branded receipts for the work.
2. No guarantee, protection, warranty, home warranty or service contract; no paying for or arranging redo work (LIC-042, D-376, `docs/decisions.md:506`).
3. No choosing for the homeowner: no auto-assign, ranking, "recommended" label, or sorting by price or score.
4. No price advice: no estimates, re-bid or "beat this price" requests, and no showing one business another's amount (PICK-026 stays coarse, or goes).
5. No scheduling of work, multi-trade bundling or materials selection.
6. No fee tied to the final bill: the 7% is of the quote.
7. No requests from outside sources without disclosure; no buying or selling of request data.
8. No introduction fee on any inspection tied to a home sale, purchase or refinance: it is a fee-free job type (LIC-015, FEE-045, RESPA section 8, D-376, D-403, D-477).
9. Pest control only for businesses that attest to a Department of Agriculture license, with every pest card saying it isn't independently verified (LIC-012, LIC-047, LIC-048; Casey's D-417, `docs/decisions.md:559`, replaces the written-answer hold).
10. No recruiting texts or calls to businesses (BIZ-048, A.R.S. 44-1282 and 44-1272, D-374, `docs/decisions.md:504`).
11. No town outside Arizona (INT-022, D-382, `docs/decisions.md:512`).
12. AI-written words only inside AI-019: reworded intake questions and the job card and project file the homeowner sees and approves before they go; never a diagnosis, price, safety call or business recommendation; AI quote summaries stay off unless Casey turns them on with the label and the policy line (AI-019, PICK-003, D-373, D-430, `docs/decisions.md:584`, which rests on legal Memo 4's points: no diagnosing or pricing in Laftly's words, homeowner approval of the card).
