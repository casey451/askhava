# Documentation trim list, group 3: Specs (from [the list](../doc-trim-fix-list-2026-12-16.md))

## 3. Specs

### `docs/spec/businesses.md`
Size 9,384 words (about 15,430 tokens at bytes/4). Readers: prompts paste the requirement text only (the part before the last " Source: ", scripts/trace_spec.py parse_requirement, scripts/gen_prompts.py paste_requirements); the Source part is read only by whole-file readers (reviewers, plan and Fable sessions, audits, trace_spec). Status: locked (kit/plan.lock line 24; plan change needed); read by T133, T235, T577, T981, T569, T379, T382, T659, T678, T683, T713, T735 (QUEUED or waiting). Already planned: nothing (docs/reviews/doc-efficiency-plan.md line 3 excludes docs/spec/).
1. **Source collapse (every requirement line, 5 to 62; 112 owner quotes):** in each Source part, delete the owner-quote prose `Casey <date>[, <qualifier>]: "<quote>"[ and "<quote>"] on <label> ` and the parentheses around the citations that follow, keeping every backticked citation in its order. Example, BIZ-042 line 46: `Source: Casey Oct 28, 2026: "So do what you recommend …" (`docs/decisions.md` line 617, `docs/decisions.md` line 626), Casey Oct 28, 2026: "Go ahead and fix everything …" on fix round 12 (`docs/decisions.md` line 499, …)` becomes `Source: `docs/decisions.md` line 617, `docs/decisions.md` line 626, `docs/decisions.md` line 499, …`. In the real file every citation stays byte for byte as a backticked path and line number (scripts/trace_spec.py needs it), and every label (for example "on fix round 12") stays; this list writes them as "line N" only because plans never pin lines (D-6770). The change needs a decision entry. Why: each quote is copied verbatim from the decisions.md line the same Source cites (checked: lines 363, 403, 430, 458, 477, 499, 531, 566, 581, 617 open with the quote; lines 251 and 294 hold the business-side and three-angle quotes, whose fix-plan D lines 253 to 288 are cited instead) and is never pasted into prompts; "Ok fix everything we need to." alone repeats 222 times across docs/spec. Also removes 9 of this file's "Ask Hava" mentions (all inside the quote "Ask Hava is not a contractor."), which the D-7316 rename sweep would otherwise have to rewrite or skip. Saves about 3,230 words (labels included; keeping the labels such as "fix round 12" saves about 2,740).
2. **BIZ-042 (line 46), the per-app steps:** the spec's three lists differ from `docs/copy/mail-app-steps.md` (the pick-alert rows there include Yahoo and "other", which BIZ-042 lacks), and `app/portals/src/email_check.rs` reads the copy file. This is a spec-versus-copy conflict: a decision entry settles which is right and makes both match. Keep the requirement text whole, since prompts paste it.
Constraints: every line 5 to 62 is cited (kit/prompts regenerate; outside them lines 34, 44, 49, 60, 62 are cited), so add or remove no line and change only the Source part in item 1; each line stays one `- **ID** text Source: …` line with at least one backticked `path:LINE` after the last " Source: "; keep every D-number in the text. When: one plan change for all 21 spec files, before the D-7316 sweep (T1010, not yet added) so the sweep never rewrites a verbatim owner quote; item 2 any time after it (BIZ-042's tasks T149, T150, T329, T450, T462, T686 are DONE).

### `docs/spec/quotes-pick.md`
Size 7,847 words (about 13,340 tokens). Readers: as businesses.md. Status: locked (plan.lock line 37); read by T992, T577, T578, T575, T576, T382, T683, T687, T689, T731, T792, T795 and others. Already planned: nothing.
1. **Source collapse (lines 5 to 61; 99 owner quotes):** as businesses.md item 1. Removes 8 "Ask Hava" quote mentions. Saves about 2,630 words.
Constraints: lines cited outside kit/prompts: 17, 22, 26, 33, 47, 50. Requirement text that prompts paste stays whole: workers never see a pointer's target. When: item 1 with the shared plan change before T1010.

### `docs/spec/messaging.md`
Size 5,123 words (about 9,120 tokens). Readers: as businesses.md. Status: locked (plan.lock line 33); read by T704, T402, T403, T634, T129, T131, T133, T379, T382, T742, T793, T825 and others. Already planned: nothing.
1. **Source collapse (lines 5 to 50; 62 owner quotes, 61 of them the two-part Twilio and email quote of `docs/decisions.md` line 403):** as businesses.md item 1. Removes 4 "Ask Hava" quote mentions. Saves about 1,690 words.
Constraints: lines cited outside kit/prompts: 20, 22, 25, 28, 30, 36, 38, 42, 43; line count fixed. When: shared plan change before T1010.

### `docs/spec/intake.md`
Size 6,674 words (about 10,870 tokens). Readers: as businesses.md; the "Intake order" table (lines 56 to 75) is read whole by intake tasks. Status: locked (plan.lock line 29); read by T137, T299, T237, T238, T239, T159, T678, T680, T825, T900, T946, T947 and others. Already planned: nothing.
1. **Source collapse (lines 5 to 54; 60 owner quotes):** as businesses.md item 1, including the six withdrawn lines 32, 35, 38, 39, 40, 46, whose Source becomes only `docs/decisions.md` line 581, `docs/decisions.md` line 590 or `:591`. Removes 5 "Ask Hava" quote mentions. Saves about 1,420 words.
Constraints: lines cited outside kit/prompts: 9, 10, 16, 33, 42, 45, 48, 51, 53, 54, 55, 60, 62, 64, 69, 71, 72 (60 to 72 are table rows: leave the table as is). When: shared plan change before T1010.

### `docs/spec/ops-recovery.md`
Size 5,316 words (about 9,390 tokens). Readers: as businesses.md. Status: locked (plan.lock line 34); read by T634, T635, T134, T135, T139, T986, T989, T141, T395, T659, T678, T740 and others. Already planned: nothing.
1. **Source collapse (lines 5 to 58; 51 owner quotes):** as businesses.md item 1. Saves about 1,320 words.
Constraints: lines cited outside kit/prompts: 5, 6, 8, 17, 19, 26, 40, 47. When: shared plan change before T1010.

### `docs/spec/consent.md`
Size 4,559 words (about 7,980 tokens). Readers: as businesses.md. Status: locked (plan.lock line 26); read by T578, T237, T238, T239, T740, T821, T946, T950. Already planned: nothing.
1. **Source collapse (lines 5 to 40; 38 owner quotes, 19 of them the consent-by-texting quote of `docs/decisions.md` line 566):** as businesses.md item 1, including withdrawn line 10. Saves about 1,050 words.
Constraints: lines cited outside kit/prompts: 9, 11, 14, 17, 20, 22, 25, 26, 29, 35, 36, 38, 39. When: with the shared plan change before T1010.

### `docs/spec/website.md`
Size 2,800 words (about 4,990 tokens). Readers: as businesses.md. Status: locked (plan.lock line 41); no open task reads it. Already planned: nothing.
1. **Source collapse (lines 5 to 34; 38 owner quotes):** as businesses.md item 1. Removes 3 "Ask Hava" quote mentions. Saves about 890 words.
2. **WEB-015 (line 19):** replace the quoted long not-a-contractor statement with "WORD-002's long form, word for word". Why: WORD-002 (wording.md line 6) owns that sentence and its Spanish form. Saves about 35 words.
Constraints: lines cited outside kit/prompts: 8, 11, 12, 13, 19, 21, 29. A later task listing WEB-015 must also list WORD-002 (WEB-015's tasks T521, T201, T203 are DONE). When: item 1 with the shared plan change; item 2 after T1010.

### `docs/spec/terms.md`
Size 3,315 words (about 6,080 tokens). Readers: as businesses.md. Status: locked (plan.lock line 40); no open task reads it. Already planned: nothing.
1. **Source collapse (lines 5 to 39; 32 owner quotes):** as businesses.md item 1. Saves about 860 words.
Constraints: lines cited outside kit/prompts: 13, 25, 30. When: shared plan change before T1010.

### `docs/spec/fees.md`
Size 3,583 words (about 6,650 tokens). Readers: as businesses.md. Status: locked (plan.lock line 27); read by T132, T983, T984, T988, T989, T242, T235, T380, T381, T680, T683, T687 and others. Already planned: nothing.
1. **Source collapse (lines 5 to 57; 36 owner quotes, plus the Nov 3 voice-call quote on withdrawn line 44):** as businesses.md item 1. Removes 9 "Ask Hava" quote mentions. Saves about 810 words.
2. **FEE-036 (line 40):** keeps its $0 fee decision definition; no cut. The same definition stays in PICK-021, PICK-022, PRIV-005 and SEC-006 too, because prompts paste each requirement alone.
Constraints: lines cited outside kit/prompts: 5, 23, 31, 32, 33, 34, 36, 40, 41, 44, 53, 55, 56. When: shared plan change before T1010.

### `docs/spec/licensing.md`
Size 3,363 words (about 6,230 tokens). Readers: as businesses.md. Status: locked (plan.lock line 31); read by T134, T242, T959, T575, T576, T687, T942, T943. Already planned: nothing.
1. **Source collapse (lines 5 to 52; 34 owner quotes):** as businesses.md item 1. Saves about 750 words.
Constraints: lines cited outside kit/prompts: 11, 28, 50. When: shared plan change before T1010.

### `docs/spec/job-cards.md`
Size 2,329 words (about 4,210 tokens). Readers: as businesses.md. Status: locked (plan.lock line 30); read by T134, T379, T735, T900, T1004. Already planned: nothing.
1. **Source collapse (lines 5 to 29; 26 owner quotes, including withdrawn line 15):** as businesses.md item 1. Removes 2 "Ask Hava" quote mentions. Saves about 670 words.
Constraints: lines cited outside kit/prompts: 23, 27. When: shared plan change before T1010.

### `docs/spec/wording.md`
Size 2,774 words (about 5,020 tokens). Readers: as businesses.md. Status: locked (plan.lock line 42); read by T992, T944. Already planned: nothing.
1. **Source collapse (lines 5 to 36; 24 owner quotes, including the Nov 3 voice-call quote):** as businesses.md item 1. Removes 3 "Ask Hava" quote mentions. Saves about 630 words.
Constraints: lines cited outside kit/prompts: 6, 11, 17, 18, 24, 28, 36. WORD-002 (line 6) stays the owner of the not-a-contractor sentences that website.md item 2 points to. When: shared plan change before T1010.

### `docs/spec/security.md`
Size 4,404 words (about 7,600 tokens). Readers: as businesses.md. Status: locked (plan.lock line 39); read by 28 open tasks (T129, T132, T133, T135, T138, T983, T984, T986, T988, T989, T991, T299 and others). Already planned: nothing.
1. **Source collapse (lines 5 to 59; 22 owner quotes):** as businesses.md item 1. Removes 2 "Ask Hava" quote mentions; `ASKHAVA_CLIENT_IP_HEADER` (line 44) and `ASKHAVA_MIGRATION_DATABASE_URL` (line 56) stay for the D-7316 sweep. Saves about 580 words.
Constraints: lines cited outside kit/prompts: 8, 30, 36, 42, 51, 55, 56, 59. When: with the shared plan change before T1010.

### `docs/spec/calls.md`
Size 1,806 words (about 3,230 tokens). Readers: as businesses.md. Status: locked (plan.lock line 25); read by T635, T131. Already planned: nothing.
1. **Source collapse (lines 5 to 29; 19 owner quotes):** as businesses.md item 1. Removes 4 "Ask Hava" quote mentions. Saves about 435 words.
Constraints: lines cited outside kit/prompts: 5, 6, 9, 11, 29. When: shared plan change before T1010.

### `docs/spec/lifecycle.md`
Size 1,794 words (about 3,340 tokens). Readers: as businesses.md. Status: locked (plan.lock line 32); read by T680, T945, T948, T953. Already planned: nothing.
1. **Source collapse (lines 5 to 32; 19 owner quotes):** as businesses.md item 1. Removes 1 "Ask Hava" quote mention. Saves about 375 words.
Constraints: no line cited outside kit/prompts; line count fixed (prompts cite up to line 32). When: shared plan change before T1010.

### `docs/spec/quiet-hours.md`
Size 726 words (about 1,320 tokens). Readers: as businesses.md. Status: locked (plan.lock line 36); read by T704, T402, T403, T683, T713, T735, T792, T793, T900. Already planned: nothing.
1. **Source collapse (lines 5 to 13; 9 owner quotes):** as businesses.md item 1; the Source parts (344 words) are as long as the requirements (343). Saves about 310 words.
Constraints: lines cited outside kit/prompts: 5, 8. When: shared plan change before T1010.

### `docs/spec/accessibility.md`
Size 1,576 words (about 2,730 tokens). Readers: as businesses.md. Status: locked (plan.lock line 22); read by T992, T144, T731, T735, T740. Already planned: nothing.
1. **Source collapse (7 owner quotes):** as businesses.md item 1. Saves about 295 words.
Constraints: line cited outside kit/prompts: 9. When: shared plan change before T1010.

### `docs/spec/ai.md`
Size 3,118 words (about 5,280 tokens). Readers: as businesses.md. Status: locked (plan.lock line 23); read by T137, T989, T299, T237, T238, T239, T392, T1000, T1004, T1006. Already planned: nothing.
1. **Source collapse (12 owner quotes):** as businesses.md item 1. Saves about 275 words.
Constraints: lines cited outside kit/prompts: 7, 22, 25, 27, 30, 33. AI-018 (line 22) owns the one AI wording; leave it whole. When: shared plan change before T1010.

### `docs/spec/privacy.md`
Size 1,853 words (about 3,430 tokens). Readers: as businesses.md. Status: locked (plan.lock line 35); read by T133, T134, T986 (QUEUED, lists PRIV-028), T392, T713, T740, T742, T761, T900, T939, T944, T945 and others. Already planned: nothing.
1. **Source collapse (6 owner quotes):** as businesses.md item 1. Saves about 120 words.
Constraints: lines cited outside kit/prompts: 8, 9, 11, 14, 24, 28, 33. When: with the shared plan change before T1010.

### `docs/spec/index.md`
Size 496 words (about 840 tokens). Readers: anyone opening docs/spec (AGENTS.md line 17 and docs/ai-operating-manual.md line 39 point here); not read by trace_spec (SKIP_FILES). Status: locked (plan.lock line 28); no open task reads it. Already planned: nothing.
1. **Checks (lines 19 to 28):** inaccurate: the list gives four checks, but scripts/trace_spec.py (docstring lines 1 to 12, patterns lines 37 to 74) also fails on wording that implies the brand is a contractor (WORD-022) and on banned descriptions such as "connect you with" (WORD-023), excusing the rule lines in WORDING_RULE_IDS and matches ending in a domain (D-3402). Replace the four bullets with "the checks in the docstring of `scripts/trace_spec.py`" plus one line naming WORD-022 and WORD-023, so the list cannot drift again. Saves about 40 words and fixes the omission.
2. **Format, Source bullet (line 15):** replace the restated order of authority ("Order of authority: … then everything else") with "Order of authority: `docs/sources.md` section Order of authority." Why: that section owns the order. Then add one sentence that item 1 of the other files needs: "A `docs/decisions.md:N` citation stands for the decision or owner approval recorded on that line; the owner's words are quoted there, not here." Net saves about 5 words; makes the Source collapse safe.
Constraints: D-161's TERMS-017 note stays; index.md line 3 is cited by D-482 (decisions.md), so keep line 3 where it is. When: in the same plan change as the Source collapse.

### `docs/spec/recurring.md`
Size 346 words (about 710 tokens). Status: locked (plan.lock line 38); read by T687. Already tight: only REC-009 and REC-011 carry an owner quote (about 30 words, apply businesses.md item 1 with the rest).

Group total: about 18,800 words removable of 73,186.
