# Documentation trim list, group 6: Brains, test design and the decision log (from [the list](../doc-trim-fix-list-2026-12-16.md))

## 6. Brains, test design and the decision log

### `docs/test-design.md`
Size 84,855 words (about 128,700 tokens at bytes/4). Readers: grep by TD- ID; gen_prompts pastes one entry row (`^| TD-XXX-NN |`, 5 cells split on `|`) or one journey (section `## 5.`, paragraphs from `**J# `, with the section 5 intro prepended to every journey); queued T958 to T962 read it. Status: locked (kit/plan.lock); owned by T511 (BLOCKED; preambles only, and D-3891 item 5 says it hands in nothing). Already planned: T511 preambles and section intros only; T514 reports growth.
1. **Vector-catalog entries, lines 943 (TD-INT-61, 2,301 words), 948 (TD-INT-66, 1,128), 949 (TD-AI-33, 951), 950 (TD-AI-34, 764):** each lists every literal test phrase, which the owned table-driven test files (app/intake/src/tests/age_stop_forms.rs, age_stop_school.rs, app/privacy/src/tests/scrub_age_words.rs, scrub_sentence_end.rs) already hold verbatim (checked: sample phrases found in age_stop_forms.rs). Keep per entry: file, T and every D-number, each tier rule with one example phrase, the exclusion rules, and "full vector table: <file>". Why: 5,144 words returned whenever anyone greps INT-038 or AI-002; no open task pastes these four (none lists them). Saves about 3,800 words. Needs a plan change: rule 8 makes test-design the oracle, so the decision must say the vector table in the owned test file is the full case list.
2. **Served-route tail, lines 515, 578, 665, 774 to 781 (TD-SEC-43 to TD-SEC-49 and neighbors), 928:** the same three clauses repeat in each: "every response carries `Cache-Control: no-store`", "a cross-site `POST` (by `Sec-Fetch-Site` or `Origin`) or one with a wrong CSRF token is refused, changes nothing and is logged as a security event" (13 entries), "Each served `GET` page has its `PAGE_STATES` entry in `tests/a11y/page_states.ts` and is axe-clean at 320, 768 and 1280 (D-2128)" (11 entries). Say them once as a named shared clause in a new block after line 956 (for example "Served-route clause (D-2128)"), shorten each entry in place to "served-route clause (D-2128)", and make `paste_tests` in scripts/gen_prompts.py (locked) append the clause text when an entry names it, so a pasted entry stays self-contained. Saves about 500 words.
3. **Fake-data boilerplate (12 entries, grep "PostgreSQL, fake data and 555 numbers"):** restates section 1 rule 5 and the Integration row of section 2 (line 33); CLAUDE.md rule 3 is in every prompt. Cut in place. Saves about 85 words.
4. **Stale "until" clauses, line 462 (TD-PICK-60: "the stored pick number is B's page place, 2, until T441 (D-3999)") and line 545 (TD-CALL-19: "the only state until T407 stores it"):** T441 and T407 are DONE in state.json, so the clause describes a past interim. Check the tests (tests/integration/tests/pick_bound_business.rs lines 8, 13, 199, 539 carry the same "until T441" wording; tests/integration/tests/withdrawn_optout_safety.rs line 500) and reword both entry and test comments to the current behavior, in place. Accuracy fix.
5. **Section 7.16 heading, line 811, and the catalog key, line 135:** 98 of the 146 entries under "Operations and recovery" are other areas (24 INT, 13 SEC, 12 PICK, 10 BIZ, 6 CON, 5 AI, 4 each LIC/JOB/FEE), appended there because no line may be added above a cited line. Rename line 811 in place to say later entries of every area are appended here, and add to line 135 "find an entry by its ID, not its section". Organization fix, no saving.
6. **Section 8, lines 959 to 961 (K6, K8, Stage 1 bullets):** finished kit steps written as future work. Merge into one line "Done in the kit (K6, K8) and stage 1: ..." keeping K6, K8, C1 to C2e and section references. Saves about 90 words.
Constraints: last cited line 941 (kit/tasks.json cites up to 938, a hand-off 941); lines 1 to 941 shorten in place only, so items 2 to 5 rewrite lines without adding or removing any; item 1 and 6 lines are after 941 and free. Entry IDs, order, section numbers and section 1 rule numbers stay (D-3891); no `|` inside a cell; `## 5.` and `**J# ` markers stay; rewrite kit/plan.lock and regenerate prompts. When: plan change; after T511 is released or closed and T958 to T962 merge.

### `docs/decisions-current.md`
Size 30,592 words (about 48,500 tokens). Readers: none point here yet; T514 makes it the first read of every session. Status: owned by T626 (queued) and T142 (queued). Already planned: T720's plan (docs/reviews/decision-digest-plan.md); T626 brings it current; T514 reports its growth.
1. **Lines 65 (D-1932, D-1933) and 72 (D-3347):** rule text is over 300 characters since the D-7316 commit, so `python3 scripts/check_decision_digest.py` fails on main ("2 problem(s), 1447 entries pending"). Shorten each in place, for example drop "until the D-7316 sweep renames them to `laftly_*` before T127 completes" to "until the D-7316 sweep". Accuracy fix; do it first.
2. **The plan's scale is stale (decision-digest-plan.md "Digest ranges" and "Size target"):** it was measured at D-4447 with 15 pieces and piece 15 at 80,618 bytes; the log now runs to D-7316, and D-4082 onward is 1,447 entries, 2,848,774 bytes (about 10 pieces at the 300,000-byte cap), all left to the single task T626. At today's density (193,841 bytes for D-001 to D-4081) the finished digest projects to about 330 KB against the 204,800-byte target. Needs a plan change: either add piece tasks before T626 or split T626, and choose items 3 to 5 or a new target. Digest plan does not cover this.
3. **Rule-line length:** mean rule text is 167 characters against the plan's "about 120 is typical"; 326 lines exceed 200 and the excess over 150 characters totals 37,462 bytes. The plan only has each piece shorten its own lines, so lines from finished pieces T500 to T506, T553 to T558 never get trimmed. Add to T626: tighten every line over 200 characters toward 150, keeping every D-number, ID and modal word. Saves about 3,000 words.
4. **The `(area)` tag on every rule line:** repeats the `## ` heading it sits under (8,794 bytes over 915 lines), and 7 lines under Matching use off-list tags (picks, jobs, quotes: lines 311 to 317). Either make the tag optional in `RULE` in scripts/check_decision_digest.py (locked) and in the plan's line shape, or keep it for grep context and normalize the 7 lines to `matching`. Saves about 1,300 words if dropped.
5. **`## Runner and governance` (lines 847 to 964, 3,638 words, 23 KB, the largest section):** runner, prompt and gate rules that product sessions do not need. Move to a sibling file (for example docs/decisions-current-runner.md) read by harness tasks, with a one-line pointer left in its place and the checker taught to read both. Moves about 3,600 words out of the product sessions' read.
6. **Line 3 and lines 65, 72 rename wording:** after the T1010 sweep merges, "older entries say Ask Hava" stays true but "identifiers stay until the D-7316 sweep" becomes false; cut those clauses. Saves about 40 words. When: after T1010.
Constraints: no cited lines; every number up to `Through D-4081` counted once; rule text at most 300 characters; Superseded pairs match kit/superseded_decisions.json (checked: no superseded number still has a rule line). When: item 1 now if the file can be touched, else first in T626; items 2 to 5 need a plan change before T626.

### `docs/brains/deploy-operations.md`
Size 5,454 words (about 9,400 tokens). Readers: excerpt pasted into T135, T137, T139, T145, T392 (avg 1,323 words each, the largest brain excerpt). Status: read by those 5 queued tasks; not locked. Already planned: T513 done; its `left` notes old brand on cited lines 141, 142, 149 (the T1010 sweep handles prose and domains).
1. **Section 14 heading, line 132 "Requirement map, proposed requirements and review checklist":** `brain_excerpt` pastes any section whose heading contains "checklist" whole, so all 1,122 words (the "Right already" line 134 and proposals 1 to 14) reach every reader's prompt. Edit line 132 in place to "Requirement map and proposed requirements", replace the bold line 154 "**Review checklist for deploy and operations tasks**" with "## 15. Review checklist for deploy and operations tasks", and renumber Sources (line 168) to 16 and the header pointers on lines 5 ("section 14", "section 15"). Saves no file words but about 900 prompt words per reader (about 4,500 across the five).
2. **Task-number note, line 9:** says the commissioning brief named T119 and T137, which are other tasks; the deploy tasks T019, T135, T139 are already in line 4. Empty the line in place. Saves about 55 words.
3. **Section 1 "Who this draws on", lines 13 to 20:** names every source a second time; section 15 holds them with URLs. Move each credential phrase (for example "the standard text on monitoring and paging") onto its [H#] line in section 15, and shorten lines 13 to 20 in place to tag lists or blanks, as rust-production.md section 1 already does in one line. Saves about 100 words.
Constraints: cited lines 138 to 150 keep number and text; nothing added or removed before 150; regenerate prompts. When: after T135, T137, T139, T145, T392 merge, or with prompt regeneration.

### `docs/brains/ai-intake.md`
Size 4,729 words (about 7,900 tokens). Readers: excerpt in T137, T299, T1000, T1004, T1006 (avg 1,080 words). Status: read by those 5 queued tasks. Already planned: T513 done; `left`: in-place shortening only before line 174.
1. **Section 1, lines 13 to 16 (What goes in, What comes out, What it never does, When it runs at all):** about 330 words restating AI-002 to AI-021, INT-002, INT-026, INT-027, INT-040, PICK-003, PRIV-014 from docs/spec/ai.md, which prompts paste by ID; because the lines name those IDs, `brain_excerpt` also pastes them, so AI prompts carry the requirement twice. Keep line 11's one-line contract and the authorities paragraph (line 18); shorten lines 13 to 16 in place to one pointer line each ("inputs: AI-002 to AI-004, AI-020, AI-021, INT-027, PRIV-014") or blanks. Saves about 300 words.
Constraints: cited lines 26 and 163 to 174 unchanged; nothing added or removed before 174. When: after those 5 tasks merge.

### `docs/brains/legal-terms-privacy.md`
Size 5,846 words (about 9,600 tokens). Readers: T140. Status: read by T140 (queued). Already planned: T551 done; its `left` (sentence-level tightening of sections 2 to 16, lines 11 to 151, in place) has no taker: T626 only takes T509 to T513 and T627 to T629 left items.
1. **Header line 7:** restates README's spec-precedence rule at length; replace in place with the other brains' "**Never above the spec** ([README](README.md)). `[inferred]` = ..." form, keeping the court-reading clause. Saves about 30 words.
2. **Sections 2 to 16 (T551 left item 1):** in-place sentence tightening, statute paraphrases kept whole. Saves about 400 words.
Constraints: cited lines 152 to 169 unchanged; nothing added or removed before 169; old brand on cited lines stays until a plan change (T1010 scope). When: after T140; give the T551 left items a taker in the next plan change.

### `docs/brains/sms-compliance.md`
Size 4,576 words (about 7,900 tokens). Readers: 16 queued tasks (T704, T402, T403, T129, T131 to T134, T137, T242, T237, T238 and others). Status: read. Already planned: T551 done; `left` item 2 (sections 1 to 10 in place) has no taker.
1. **Header line 7:** same long spec-precedence wording as legal line 7; replace with the README pointer form. Saves about 30 words.
2. **Sections 1 to 10 (T551 left):** in-place tightening. Saves about 350 words.
Constraints: cited lines 136 to 142 unchanged; nothing added or removed before 142. When: after its readers merge or with prompt regeneration.

### `docs/brains/payments-stripe.md`
Size 3,696 words (about 6,500 tokens). Readers: 14 queued tasks (T129, T131 to T134, T235, T141, T380, T381, T680, T689, T785 and others). Status: read. Already planned: T551 done; `left` item 3 (sections 1 to 14 in place) has no taker.
1. **Header line 7:** README pointer form, as above. Saves about 30 words.
2. **Sections 1 to 14 (T551 left):** in-place tightening. Saves about 300 words.
3. **"Right already" line 149 (and the same kind of line 134 in deploy-operations.md and the sms-compliance.md section 9 table):** praise of what the plan already does; it names many IDs, so `brain_excerpt` pastes it (1,095 words across the 14 payments prompts, 510 across deploy's). Have `brain_excerpt` in scripts/gen_prompts.py (locked) skip lines starting "**Right already:**" and sections whose heading says "already do right". No file change; saves about 1,600 prompt words now.
Constraints: cited lines 102 and 153 to 160 unchanged; nothing added or removed before 160. When: item 3 needs a plan change.

### `docs/brains/rust-production.md`
Size 3,509 words (about 6,700 tokens). Readers: 29 queued tasks get its checklist pasted. Status: read; uncited, may reorganize. Already planned: T551 done; `left` item 5 (section 4 against section 5) has no taker.
1. **Section 4 "Anti-patterns to refuse", lines 256 to 273:** 12 of 16 bullets restate checklist items or R rules (format! SQL = item 8, vendor call in a transaction = 11, blocking = 10, set_var = 18, allow = 20, anyhow = 3, logging = 5 and 6, Debug = 6, instrument = 17, GET = 22, new crate = 23, proof fields = 7). Fold the four unique ones into the checklist (unwrap/expect outside startup; status as a string or `==` outside status.rs, SEC-031; `_ =>` arms in error mapping; weakening a test or regenerating `.stderr`/`.sqlx` unread) and delete section 4, renumbering 5 and 6 and the header pointer on line 5. The section is never pasted, so today prompts miss those four rules. Saves about 190 words.
2. **Checklist items 21, 23, 24 (lines 297, 299, 300):** restate CLAUDE.md lines 42 to 44 and TEMPLATE lines 80 to 85, which every Rust prompt already carries; item 24 is also stale: since D-3474 build facts go to the crate NOTES.md and crate CLAUDE.md changes only for a new invariant (TEMPLATE line 85). Replace with one item "Root CLAUDE.md quality and docs rules (lines 42 to 44) hold." Saves about 45 words per prompt.
3. **Header line 7:** says to report a spec disagreement "in your PR and docs/for-casey-review.md"; README line 3 (which every header points to) says the task report and docs/decisions.md. Use the README pointer form. Accuracy fix.
Constraints: no cited lines; R1 to R18 keep their numbers. When: after the reading tasks merge or with prompt regeneration.

### `docs/brains/postgres-operations.md`
Size 2,691 words (about 5,000 tokens). Readers: T139, T141, T142. Status: read. Already planned: T551 done; `left` item 4 (section 1 repeats sources) has no taker.
1. **Lines 9 and 10:** line 9 is line 10 without its last sentence (a duplicate "Marks:" line). Empty line 9 in place. Duplication fix.
2. **Section 1, lines 13 to 22 (T551 left):** move each author credential onto its section 5 line, shorten lines 13 to 22 in place to one pointer line. Saves about 110 words.
3. **Header line 7:** same disagreement-destination mismatch as rust-production.md line 7; use the README pointer form. Accuracy fix.
Constraints: cited line 56 unchanged; nothing added or removed before 56. When: after T139, T141, T142.

### `docs/brains/operator.md`
Size 2,914 words (about 4,700 tokens). Readers: none (reads 0). Status: free; uncited. Already planned: T551 done.
1. **Section 6 row D-455, line 98, and "Who reads it" line 4 "the re-plan pass after the hand-run test (D-455)":** D-455 is superseded by D-495 (kit/superseded_decisions.json; digest line 24: the build runs at full scope, the hand-run playbook is the script for the first real weeks, the first re-plan is the stage-1 exit review). Mark the row superseded and fix line 4. Accuracy fix.
2. **Header line 7:** README pointer form. Saves about 30 words.
When: now if brains may change with a decision entry (README line 3).

### `docs/brains/README.md`
Size 664 words (about 1,200 tokens). Readers: none. Status: free. Already planned: T513 done.
1. **"How a session uses a brain" item 4, line 26:** "the three new brains' other proposals wait for the re-plan after the hand-run test" is stale: D-495 replaced that re-plan with the stage-1 exit review. Fix in place. Accuracy fix.
2. **Line 3 and item 5 (line 27):** "a change still needs a decision entry" and "A brain is corrected by a plan change with a decision entry" say it twice; keep item 5. Saves about 15 words.

### `docs/brains/accessibility-forms.md`
Tight after T513 (excerpts avg 250 words); only in-place sentence tightening before cited line 156 remains (T513 left item 2), under 50 words of real gain.

### `docs/brains/contractor-lead-experience.md`
Tight after T513; old-brand lines 106 and 132 wait for the T1010 sweep or a plan change unpinning line 132.

### `docs/brains/email-deliverability.md`
Tight after T513. Checklist line 122 still says From "Ask Hava" <jobs@notify.askhava.com>, while D-3347 (digest line 72) gives jobs@notify.laftly.com and line 125 already says laftly.com; it is pasted into 8 prompts. The T1010 sweep rewrites it; check it did (it is a prose and domain line, not a rename record).

### `docs/decisions.md`
Append-only history, 970,270 words (6,725,315 bytes, 3,536 entries to D-7316); never rewritten, so nothing in it can shrink. Prompts already paste only each entry's choice (`decision_excerpt`, D-3530, 450 characters), so entry length reaches readers only on a grep. Worth doing beyond the digest plan: one forward-only check on new entries, a warning above about 4 KB that asks for the analysis to go in the task report or review file with the entry keeping Question, Choice, Reason, Source (81 entries over 8 KB hold 853,277 bytes today). Optional and small. Governance line 59's `Choice:` form is missing the colon in 447 of the 544 entries since D-4447, but `CHOICE_START` matches the bare word, so no action is needed.

Group total: about 10,700 words removable of 1,131,243.
