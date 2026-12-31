# Sources: fingerprint and order of authority

`sources/` is the read-only input package. It must never change in this repository (BUILD_BRIEF section 2, rule 7).

## Fingerprint

- Files under `sources/`: **104**
- List: `kit/sources.sha256` (one `sha256sum` line per file, sorted by path, paths relative to the repository root)
- Combined digest (sha256 of `kit/sources.sha256` itself):
  `ed9f15e377d96323a9d46609e0e78d93d4378e6b1ea9c7d6e2f66926317d863d`

Verify from the repository root:

```
sha256sum -c --quiet kit/sources.sha256      # silent and exit 0 if every file is unchanged
sha256sum kit/sources.sha256                 # must print the combined digest above
find sources -type f | wc -l                 # must print 104 (catches added files)
```

The `Ci` workflow runs the first command on every push and pull request. Note that `sha256sum -c` catches edited or deleted files; an added file is caught by the file count.

## Order of authority

Casey's newest dated instruction, logged word for word in `docs/decisions.md`, wins over every older rule, source file and decision, those below included. Otherwise, when two inputs disagree, the one higher in this list (the lower number) wins.

1. **Decision layer.**
   - `BUILD_BRIEF.md` decides **how** the build is done.
   - `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md` decides **what** is built. Where it and any other source disagree, it wins (its "How to read this file").
   - If `BUILD_BRIEF.md` and the changes file conflict with each other: the changes file wins on **what** is built and the brief on **how**; decide, log both lines and the choice in `docs/decisions.md`, and keep going (`BUILD_BRIEF.md:539`, D-038; the rule tightened in `docs/governance.md` section 4, D-479).
2. **Base spec:** `sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md`, except where the changes file overrides it.
3. **Tests:** the digital twin `sources/01_spec/hhq_twin/` and its review tests (`review_tests.py`). The twin is stale on brand, trades and fees (see below) until it is updated in build Stage 1.
4. **Everything else:** the website prototype, business and design documents, reviews, the legal record, and history (`sources/03_business_and_design/`, `04_reviews/`, `05_history/`, `06_briefs_sent_to_other_ais/`, `07_legal/`, `02_build_plan/`). `02_build_plan/Kit_Plan_Before_Coding.md` states the same order: changes file, then v9.3, then tests, then the prototype and history.

## Superseded rules

Each row is a conflict listed in the table in "How to read this file" of `Changes_Since_v9.3_AUTHORITATIVE.md` (row numbers below count that table's rows from the top; "section 3" means that file's section 3, final decisions). Do not build the old value.

| # | Old rule (where it appears) | Authoritative value | Table row / section |
|---|---|---|---|
| 1 | Ongoing services count as **2 months** (`All_Services_Expansion_and_Role_Play_Changes.md`, Fees section) | Ongoing services count as **4 months** (a $150/month pool account counts as $600, so the fee is $42) | Row 1; section 3 |
| 2 | Quote window and other items listed as open (same file's decision checklist) | All decisions are settled | Row 1; section 3 |
| 3 | Ask Hava is a directory plus quotes; invite about 690 directory listings (`Ask_Hava_Quotes_Brand_and_Copy_Brief.md`) | The old directory is **deleted**; the brand (now Laftly, D-3347) is the quote service only | Row 2; section 1 |
| 4 | "Your first win is free" for everyone (same file) | Free first win only for businesses joining in the **first 90 days** | Row 2; section 3 |
| 5 | "Up to 4 contractors per trade" (`Havasu_Home_Quotes_Business_Plan_and_Blueprint_v9.md`) | **No cap**: every qualified, opted-in business gets every matching card | Row 3 |
| 6 | Refund needs "2 attempts on 2 different days" (same file) | **2 attempts at least 3 hours apart within 72 hours** | Row 3 |
| 7 | Homeowner picks by replying YES (same file) | Pick by a **code texted to the homeowner's phone** (`2 YES` by text still works) | Row 3 |
| 8 | Fees $45 / $59 / $149 (same file), then $25 / $75 / $199 (row 3) | **7% of the chosen quote, $25 minimum, $299 maximum**, rounded down to the cent; monthly services on 4 months | The owner, Dec 27 and Dec 31, 2026 (D-7732) |
| 9 | Brand "Havasu Home Quotes" (same file, and the twin); then brand "Ask Hava", "Ask Hava for Business", Ask Hava LLC and askhava.com (the changes file, section 1), superseded by Casey on Nov 12, 2026 (D-3347) | Brand **Laftly** (and Laftly for Business), in English and Spanish; legal entity **Laftly LLC**; domain **laftly.com**; email from `jobs@notify.laftly.com` | Rows 3 and 4; section 1; D-3347 |
| 10 | Twin: 5 trades, old fees, old brand (`01_spec/hhq_twin/`) | Twin is updated in build Stage 1 to 25 categories, new fees and all changes in the changes file | Row 4 |
| 11 | "Every quote shown, never ranked"; "Insurance on file: Yes/No"; "skip tenant requests"; texting "cancel" to close a job (website prototype, brand brief, revision notes) | The wording and rules in the changes file's section 7 win | Row 5 |
| 12 | Any build-plan copy exported before the Oct 27 reviews: sessions flip "passes"; K9 runs real app tasks; build 1 to 2 weeks (the copies in `02_build_plan/` are already updated) | Runner-only completion, practice-task rehearsal, revised estimates (changes file section 8) | Row 6 |
| 13 | Grok review, "Conflicts" item 1: goal possibly $20k to $50k **a month** | Goal is **$20k to $50k a year** | Row 7; section 3 |
| 14 | Grok review, "Conflicts" item 2: no homeowner details may go to any AI | Zero-retention AI is allowed, **after** a plain-code scrub | Row 8; section 3 |

**Owner rulings that overrule the changes file.** Casey's owner ruling of November 10, 2026 (D-2407) overrules the changes file's split-job lines (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:41`'s "no job splitting" as a platform check, `:208` and `:241`): there is no split-job check, each handyman job is judged by its own price, and the source file stays unedited. Fable's ruling on Casey's delegation (D-7278) parks the changes file's INT-020 clause "with an AI second opinion on scrubbed text" (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:92`): AI-028 allows no AI call before the consent text and the ZIP and area check, so business messages are answered from the widened phrase list alone, and the source file stays unedited. Casey's owner ruling of December 23, 2026 (D-7629) overrules the changes file's garage-door line (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:240`'s "**Garage doors:** off at launch", and the same words at `sources/07_legal/Legal_Decisions_Record.md:23`): garage doors are on at launch for the Arizona license classes in LIC-005, junk removal stays off, and the source files stay unedited.

## Superseded by decision

Rows set by a logged decision rather than the changes file's table (moved from `docs/constitution.md` section 2). Do not build the old value.

| Old value | Authoritative value | Source |
|---|---|---|
| Build in test mode alongside the hand-run test (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:70`) | The 4 to 6 week hand-run test (`docs/pilot/hand-run-test.md`) comes before Casey replies `approved to build` at Gate P; no new requirements until the re-plan pass after it | D-455, `docs/decisions.md:619` |
| Six launch-open pilot trades (D-418) | Every enabled category is launch-open; a category takes requests at 2 or more active businesses | D-459, `docs/decisions.md:623` |
| Price lock 12 months for early joiners (D-197), then 6 months (D-465) | **No early-joiner price lock**: every business pays the published fee in effect at the pick (FEE-040 withdrawn) | D-1494, `docs/decisions.md:1102` |
| v9.3 host Render by default (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:66`) | Railway Pro if its Backups tab shows point-in-time recovery, otherwise Render | `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:72` |
| v9.3 backup person (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:429`, `sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:464`, `sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:704`) | None for now; safe mode after 24 hours without Casey | `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:73` |
| v9.3: describe the model to Twilio support before registering (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:253`, `sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:696`) | Superseded: Casey sends the written eligibility question first, and registers only after Twilio's answer and once the full site is live (TERMS-014, D-305, D-477) | `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:160`, `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:173` |
| "Insurance on file: Yes/No" (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:48`, `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:64`, `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:144`) | "Insurance (business-reported): Yes/No" | `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:190`; `BUILD_BRIEF.md:452` |
| Gate A owner approval (`sources/02_build_plan/Kit_Plan_Before_Coding.md:39`) and owner approvals of K2b and K3 | Gate A removed; K2b and K3 decided by Claude and logged | `BUILD_BRIEF.md:533`, `BUILD_BRIEF.md:538` |
| Required checks `ci`, `twin`, `security`, `a11y` | `Ci`, `Twin`, `Ally` (security runs inside `Ci`) — a *how* item, so the brief wins | `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:296`; `BUILD_BRIEF.md:259` |
| Open questions: "legally safest" first (`BUILD_BRIEF.md:537` before this change) | What a normal customer or business would expect, unless a cited law, written vendor rule, physical safety, or someone's money or private details forbids it | D-7732 |
| Junk removal off at launch (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:249`) | On for bulky items and cleanouts | D-7732 |
| Owner actions 1 to 14, a paid outside tester and counsel before going live (D-3080, D-7707) | The eight checks of `docs/pilot-checklist.md`; an open Critical or High finding still blocks | D-7732 |
| The introduction fee of $25 / $75 / $199 by job size, and its $75 cap on monthly work (`sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:59`) | 7% of the quote, $25 minimum, $299 maximum; monthly work at 4 months | D-7732 |
