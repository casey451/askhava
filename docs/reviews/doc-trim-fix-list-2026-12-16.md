# Documentation trim list (December 16, 2026)

Companion to `docs/reviews/codebase-clarity-fixes-2026-12-15.md` (structure) and `docs/reviews/doc-efficiency-plan.md` (the D-3856 compaction pass that queued tasks T507 to T514, T551, T552, T625 to T629, T141 and T171 carry out). This list covers what that pass leaves: wording, repetition across files and stale lines in the documents AI sessions read most. It was measured on `main` aa1607d83. Every entry names the file's status; most files are owned or read by queued build tasks, or locked, so the work waits as each entry says.

## What was cut on December 16

No queued or running task reads or owns these, so they were fixed in this list's PR:

- `docs/architecture/harness-runner.md`: regrouped from 28 lines (one of 29,723 characters) into about 180 short bullets under headings, with no fact removed (map `docs/reviews/doc-maps/doc-trim-2026-12-16.json`, checked by `scripts/check_doc_compaction.py`). Its word count did not fall, because nearly every word is an ID, name or rule; the gain is that one fact can be found and read alone. Two stale values are marked with today's: lanes 5 (D-6956) and `crate_cap` 3 (D-4440).
- `AGENTS.md`: the decision count no longer goes stale, and its two "internal names stay on purpose" lines now say D-7316 renames them before T127.

## How to apply the rest

1. Keep every fact: each file is compacted with a map that passes `python3 scripts/check_doc_compaction.py --map <map> --base $(git merge-base origin/main HEAD)` (docs/code-docs.md section 10).
2. A line another file cites as a path and line number keeps its number and text. Many files below cannot shrink above a pinned line until a plan change retires citations that only finished tasks use (entries say which: docs/architecture.md, app/intake, app/server, app/portals and app/payments NOTES). Do that plan change first, citing IDs instead of line numbers (clarity fix 21).
3. Locked files (`kit/plan.lock`: the specs, the constitution, root CLAUDE.md, BUILD_BRIEF.md, test-design.md and others) change only by a plan change with a decision entry.
4. Order: first the citation plan change and the specs' source collapse (group 3), both before T1010, the D-7316 rename sweep, so the sweep never rewrites a verbatim owner quote, and ahead of the queued D-3856 tasks; then those tasks as planned; then each entry here once its "When" holds.
5. A file that a queued task reads is not edited until that task is DONE, or only by a plan change, so a running task never sees its input change.
6. Re-measure at claim: line numbers and sizes are as of aa1607d83.

## Summary

| Group | Files | Words now | Removable | Biggest items |
|---|---|---|---|---|
| 1. Start path and process docs | 17 | 62,157 | about 14,000 | integration-closure stale rows, constitution repeating the start path, root CLAUDE.md as the one copy of the reading path |
| 2. Architecture and design | 24 | 50,530 | about 9,200 | harness-checks bullets that repeat script docstrings, architecture.md section 2 notes, stale citations |
| 3. Specs | 21 | 73,186 | about 18,800 | owner quotes in every requirement's Source part |
| 4. Crate notes, large crates | 10 | 97,477 | about 14,200 | intake NOTES three-layer "never" entries, line pins, stale "not yet" clauses |
| 5. Crate notes, other crates | 28 | 91,863 | about 5,500 | superseded notes, guides repeating root rules |
| 6. Brains, test design, decision digest | 16 | 1,131,243 | about 10,700 | test-design entry boilerplate, digest gaps |
| Total | 116 | about 1.5 million | about 72,400 | |

## 1. Start path and process docs

### `docs/integration-closure.md`
Size 5,350 words (about 8,380 tokens at bytes/4). Readers: `scripts/stage_exit.py` at each stage exit, every plan-change session, T395. Status: read by T395 (QUEUED); not locked (IC-35 still open). Already planned: nothing.
1. **Status column, rows IC-09, IC-11, IC-12, IC-15, IC-16, IC-19, IC-21, IC-22, IC-24 to IC-27, IC-32 to IC-34, IC-37 to IC-98 (77 rows, lines 23 to 112):** stale. Each says `open`, but every owner task it names is DONE in kit/state.json. `python3 scripts/stage_exit.py --stage 4 --state <state copy>` already fails on them ("every owner ... is DONE or SKIPPED; name a live owner or close it"). Fix: one plan change closes each row with the owner's `merged_sha` from kit/state.json plus the test in its Test column, or names a live owner (the line 7 rule). Why: accuracy; every later stage exit fails until this is done. Saves 0 words, but it unblocks item 2.
2. **Closed rows (the 14 closed now plus those item 1 closes):** move them verbatim to a new docs/archive/integration-closure-closed.md. Leave one line under the table: "Closed rows: docs/archive/integration-closure-closed.md". Why: stage_exit judges only the rows present, and a closed row always passes. The live register then holds only open and tracked rows, which is what its readers need. Saves about 4,300 words (moved).
3. **Line 11 (provenance paragraph, 304 words):** replace it with one sentence: "Each row's Decision or finding column names the decision or audit that added it." Why: each D-number in the rows already records the row's source; the paragraph also lists IC ranges that items 1 and 2 retire. Saves about 280 words.
4. **Line 3:** "once T265 merges". T265 is DONE, so it becomes "Read by `scripts/stage_exit.py`". Saves about 5 words; fixes a stale line.
Constraints: no cited lines. Keep every IC ID; never renumber. `tests/test_stage_exit.py` uses fake rows only, so moving rows breaks no test. When: after T395 is DONE, or by plan change; item 1 needs a decision entry for the closures.

### `docs/constitution.md`
Size 4,963 words (about 10,292 tokens). Readers: every non-worker session at start (root CLAUDE.md "Read first" item 2); workers are told to skip it (kit/prompts/TEMPLATE.md line 13). Status: locked (plan change needed); no open task owns or reads it. Already planned: nothing ("locked blueprint, product rules").
Cold-start rule for this file: the constitution keeps one short line for every rule a start-path session needs, and points to the owner for detail. The copies that stay are named in each item.
1. **§6 to §11, lines 99 to 238 (Legal gate, Privacy, Texting, Security, Retention, Accessibility; 2,571 words):** shorten in place to one line per rule kept, each ending with a pointer to its owner for the detail, because start-path sessions read no other copy of these rules. Owners: §6 to docs/spec/licensing.md, fees.md, terms.md, wording.md; §7 to docs/spec/privacy.md and ai.md; §8 to docs/spec/consent.md, messaging.md, quiet-hours.md; §9 to BUILD_BRIEF.md §8 and docs/spec/security.md; §10 to the retention table in BUILD_BRIEF.md §8 (lines 350 to 359) and PRIV-007; §11 to BUILD_BRIEF.md §9 and docs/spec/accessibility.md. Keep in place the lines no spec file holds: the §6 gate items at lines 103 to 109 (checked: no docs/spec file names the Maricopa registered agent, the ROC website terms statement, or D-426's insurance timing). Why: these sections restate BUILD_BRIEF §8 and §9 line by line (compare line 203 with BUILD_BRIEF lines 309 to 314, and lines 215 to 224 with BUILD_BRIEF lines 352 to 359) and the spec requirements, and every session pays for them at start. Saves about 2,200 words.
2. **§2 Superseded rules, lines 20 to 45:** rows on lines 26 to 36 repeat rows 1, 3 to 9, 11, 13 and 14 of the docs/sources.md table (sources lines 40 to 53). Replace them with one pointer: "Full table: docs/sources.md Superseded rules; the five most likely to leak: root CLAUDE.md line 16". Move rows on lines 37 to 45 (decision-made supersessions: D-455, D-459, D-1494, host, backup person, Twilio question, insurance wording, Gate A, check names) to docs/sources.md under a new heading "Superseded by decision", appended after its line 55. Why: two tables on the start path; sources.md is the cited copy (26 cited lines). Saves about 500 words here (about 270 net after the move).
3. **§5 Approval gates, lines 73 to 97 (573 words):** keep only line 92 (live auto-deploy off) and line 93 (first real AI key use). Point the rest to BUILD_BRIEF.md §16 (owner, lines 531 to 557) and root CLAUDE.md "When Claude stops and asks Casey" (the short copy). Why: the table and bullets restate BUILD_BRIEF lines 533 to 553 and root CLAUDE.md line 58. Saves about 450 words.
4. **§3 Guardrails, lines 47 to 60:** keep the two facts BUILD_BRIEF §2 lacks: line 52 (a leaked key is replaced at once, Build_Plan.md line 176) and line 53 (Claude never holds a hosting key). Move both to root CLAUDE.md rule 2. Replace the section with a pointer to BUILD_BRIEF.md §2 (owner) and root CLAUDE.md "Rules that can't bend" (the short copy). Why: items 1 to 7 are BUILD_BRIEF lines 61 to 70 again, and items 8 and 9 are root CLAUDE.md lines 32 and 37. Saves about 230 words.
5. **§1 Order of authority, lines 9 to 18:** replace items 1 to 6 with a pointer to docs/sources.md "Order of authority" (owner, lines 22 to 32) and governance §4. Keep item 7 (line 18, the tie-break: legally safest, then simplest to change, then smallest). Delete the note on line 17. It is stale: it says docs/sources.md line 29 tells you to "stop and ask Casey", but line 29 now says "decide, log both lines and the choice ... and keep going" (D-479). Saves about 150 words.
6. **§12 Quality, lines 240 to 254:** items 1 to 8, 10 and 13 repeat BUILD_BRIEF §12 (lines 485 to 491), BUILD_BRIEF line 101, lines 249 to 254, and root CLAUDE.md "Quality". Keep items 9, 11 and 12 (mutation targets, no cross-module tables, status arrows) and point to the rest. Saves about 150 words.
7. **§4 Honesty, lines 62 to 71:** items 1, 2, 4 and 6 repeat root CLAUDE.md rule 4, its "Only the runner marks done" line, and BUILD_BRIEF lines 247 and 272. Keep items 3, 5, 7 and 8. Saves about 70 words.
8. **Old brand, lines 155 and 271:** "Ask Hava's own on-server check" and "Ask Hava's words". Left to T1010's sweep (D-7316) if item 1 keeps these lines.
Constraints: line 131 is cited (docs/handoff/2026-11-16-0315.md line 38, handyman). Either re-cite that single history line as "docs/constitution.md §6 Handyman", or keep lines 1 to 131 in place and shorten only within lines. Keep §13 legal holds (lines 256 to 271) whole: no other start-path file lists them. Every pointer replacement needs a doc-map under docs/reviews/doc-maps/ so that `scripts/check_doc_compaction.py` proves each removed ID and modal word survives at its owner. Point TEMPLATE line 82's "(`docs/constitution.md` banned words)" to docs/spec/wording.md (WORD-003, WORD-020) in the same change. When: plan change, any time (no task owns it).

### `CLAUDE.md` (root)
Size 847 words (about 1,658 tokens). Readers: every session, auto-loaded. Status: locked; owned by T514 and T171 (both QUEUED). Already planned: T514 adds docs/decisions-current.md before the log. Clarity fix 4 adds an AGENTS.md line and splits "Read first" item 4.
1. **"Read first", lines 5 to 11:** make this the single copy of the start reading path, one line per role. Every session: this file. Runner: BUILD_BRIEF.md §2 and §7. Worker: its prompt only (it pastes the rules; TEMPLATE line 13). Plan-change, overseer and cold start: docs/decisions-current.md, AGENTS.md, docs/constitution.md, docs/sources.md, docs/governance.md **section 1 only**, docs/ai-operating-manual.md. Then ai-operating-manual §2 steps 2 and 3 point here instead of repeating the list. Why: item 4 today sends every non-worker session through all of governance.md (3,464 words). The manual says only §1 and §2 are needed at start, and §2 is a reference matrix for plan changes. Saves about 3,080 words of reading per plan-change or overseer start. With the constitution and manual items, this file group's cold-start read drops from about 15,700 words to about 8,500.
2. **Lines 15 and 16 (authority, superseded values):** keep as the short copies. The full copies stay in docs/sources.md. Constitution §1 and §2 become pointers (constitution items 2 and 5). No change here.
3. **Rule 2, line 21:** add the two facts moved from constitution §3 (leaked key replaced at once; Claude never holds a hosting key). Adds about 15 words, but it lets constitution §3 go.
Constraints: lines 1 to 5 keep number and text (cited). Stay under 200 lines. When: fold into T514.

### `docs/risk-register.md`
Size 4,760 words. Readers: governance section 10 gate checks, audits, plan changes; no task reads it. Status: free, but a governed record (docs/governance.md section 9: every open risk keeps its mitigation and resolution criterion, and closes only with a dated note citing evidence that meets that criterion). Already planned: nothing.
1. **R-02, R-05, R-07, R-09 (lines 12, 14, 16, 18):** their own Status cells say closed or accepted (D-483, D-494, D-495), yet they sit under "Open". Move each to the Closed table with its existing dated note. Lines 20 and 21 (R-14, R-15) are cited: R-14 stays "accepted" in place; R-15 stays open while T133, T134 and T950 are queued. Saves about 250 words.
2. **R-03 (line 13) and R-08 (line 17), "closing (this PR)":** close only with evidence of each resolution criterion itself (R-03: the negative tests that turn the check red; R-08: the STATUS.md block on claude/kit-state), not with the merges of T169 and T173. Until then write "closing" without "(this PR)".
3. **R-23 to R-43 (lines 27 to 47):** every owner task is DONE except T135 (R-32), T132 (R-40) and T365 (R-42). For each other row, check the resolution criterion against what merged, then close it with a dated note (rows after line 41 move to the Closed table; rows up to 41 shrink in place). Saves about 1,700 words.
4. **R-06 (line 15, "one task per cycle") and R-20 (line 25, "measured in stage 1"):** stale. Lanes are 5 now (kit/runner.json, D-6956), and stage 1 is long done. Restate in place.
Constraints: lines 20, 21, 23, 26, 27 and 41 are cited (docs/compliance/, hand-offs); add or remove no line up to 41, or re-cite those files by risk ID first (clarity fix 21). Keep every R- ID. Each row keeps its mitigation and resolution criterion until it closes. When: now, as a governed edit with the evidence above.
### `docs/twin-warnings.md`
Size 4,438 words. Readers: no task; .github/workflows/twin.yml and docs/test-design.md point to section 6; app/intake twin_warnings_regression.rs points to section 3. Status: free. Already planned: nothing.
1. **Section 1 "How this was investigated" (lines 9 to 26), section 4 (lines 60 to 83), section 5 (lines 84 to 89):** K5 investigation evidence for dispositions already decided (D-102 to D-107). Shorten each bullet or row in place to the finding, its disposition and its D-number. Saves about 700 words.
2. **Section 6.3 "Harness change for K8" (lines 109 to 129):** T172 built the gate (D-516), and D-516 left steps 2 and 3 undone. Shorten each step in place to what happened, keeping line 125. Saves about 450 words.
3. **Section 8 (lines 190 to 197):** after the last cited line and all done (T006, D-525; T007; T172). Replace with one line: "Carried out in stage 1 (T002 to T008, T172; D-525)." Saves about 100 words.
Constraints: lines 125 and 174 are cited (kit/tasks.json, T172 and T820, both DONE). Keep sections 3, 6.1, 6.2, 6.4, 6.5 and the section 7 table whole. Make a compaction map so the check proves no fact was lost. When: now.
### `docs/build-readiness.md`
Size 2,358 words (about 3,664 tokens). Readers: governance §10 (READY gate), T142, T395. Status: read by T142 and T395 (QUEUED); free. Already planned: nothing.
1. **§4 "Before the first build task", lines 49 to 64 (727 words):** every row is done (October 29, 2026; D-494, D-495). Move it verbatim to docs/archive/build-readiness-2026-10-29.md and leave a one-line pointer. Why: dated history after the last cited line. Saves about 710 words.
2. **§3 stage rows, lines 38 to 41 and 45:** the task lists and counts are stale. kit/tasks.json today holds stage 2: 80 (row says 77), stage 3: 29 (25), stage 4: 237 (93), stage 6: 123 (26). Line 34 already defines a stage as its stage value. Replace each parenthetical with "(tasks with stage value N)", as the stage 5 row (line 42) does. Saves about 300 words.
3. **§2 Evidence, lines 11 to 28 (313 words, "as of this audit", October 28):** shorten each row in place to area, result and D-number. Line 21 "pending E-2 to become required" is stale: E-2 is done (§4 item 2, D-494). Saves about 150 words.
Constraints: lines 32, 41 and 42 are cited (docs/audits/, kit/tasks.json, hand-offs). On line 41, change only the parenthetical task list and keep the exit-test text. Add or remove no line above 42. When: after T142 and T395 are DONE, or by plan change.

### `docs/ai-operating-manual.md`
Size 2,990 words (about 4,536 tokens). Readers: every non-worker session at start. Status: owned by T512 and T514 (QUEUED); not locked. Already planned: T512 (§2 steps 4 and 6 as state one-liners; §3 table cut; brand in §3), T514 (digest pointer), clarity fix 17 (split long sentences). The items below go further: they remove copies rather than split them.
1. **§5 "Doing a build task", lines 68 to 77 (383 words):** workers follow kit/prompts/TEMPLATE.md, which holds the same steps: Definition of done, End routine, and the NOTES/architecture rule at TEMPLATE lines 84 and 85. Keep one line pointing to the prompt, plus the two facts TEMPLATE lacks: cite the applied brain principle in the PR (line 70), and docs/architecture.md sections 7 to 12 only unless harness (line 76). Saves about 300 words.
2. **§8 bullet 4, line 101 (321 words):** it restates BUILD_BRIEF line 271 (requeue and setup-failure rules) almost word for word. Keep the three command forms (`--requeue`, `--plan-fix`, plan-gap) and the D-numbers, and point to BUILD_BRIEF.md line 271 for the conditions. Saves about 220 words.
3. **§2 worker paragraph, line 32 (222 words):** it repeats TEMPLATE's start routine step 2 and Output discipline. Its T443 clause is stale: T443 is DONE, and the grep marker is present in backup-runner.yml. Keep: "A worker follows its prompt's start routine and Output discipline; the session pastes Output discipline into reviewer and fix-round prompts; the backup job gives subagents a one-hour cache and saves Bash output over 15,000 characters to a file (D-1317)." Saves about 170 words.
4. **§7 step 4, line 88 (159 words):** decision numbering repeats governance §3 item 6 (line 64). Keep the command and the interim-rule pointer (D-1036, D-1064, D-1075, D-1144), and drop the restated explanation. Saves about 100 words.
5. **§4 items 4, 5, 6 and 8, lines 61 to 63 and 65:** repeat root CLAUDE.md rules 2, 3 and 4 and its working rules. Merge them into one line: "Root CLAUDE.md's rules hold; here is why they matter:" and keep each item's one "why" clause. Saves about 60 words.
6. **§8 bullet 5, line 102:** the lane counts "5 since D-5554, 7 from D-3269" repeat BUILD_BRIEF line 209 and governance line 53. Write "`kit/runner.json` lanes" only. Saves about 15 words.
Constraints: no cited lines. Keep the "under 250 lines" note. When: fold into T512, or into T514 (it runs after T512).

### `BUILD_BRIEF.md`
Size 9,539 words (about 14,882 tokens). Readers: runner sessions read §2 and §7 at each cycle (line 238); everything else is cited by line from docs/spec/ and code. Status: locked; no task owns or reads it. Already planned: nothing.
1. **Line 3, "Read this first, every session.":** this contradicts root CLAUDE.md line 7 (§2 and §7 per runner cycle) and TEMPLATE line 13 (workers skip the brief). A session that obeys it reads the whole file (about 15k tokens). Change in place to "Sessions read the sections root CLAUDE.md names; the rest by section when needed." The line is uncited (cited lines up top: 1 and 7). Saves up to about 7,000 words of reading for any session that follows line 3.
2. **§0 Casey's setup, lines 13 to 36 (402 words):** one-time setup, done October 27 to 29, 2026 (D-494). Shorten each step in place to a few words with its outcome, keeping line 33 (cited) whole. Saves about 300 words.
3. **Appendix C, lines 607 to 617 (117 words):** phone fallback from before the scheduled task existed. It comes after the last cited line (603), so move it to CC_START.md (the fallback page; clarity fix 3) or the archive. Saves about 115 words.
4. **Stale cited lines in §7:** line 227 says "Claude's pushes and comments carry Casey's own GitHub identity". Since D-483 and D-494, the Actions runner pushes as the Claude GitHub App (line 213 says so; docs/build-readiness.md §4 item 3). Line 214, "Until D-486 flips the flag", is stale: backup_runner has been "on" since October 29, 2026 (kit/state.json). Lines 247 ("K8 establishes ...") and 286 to 291 (checks K8 and K9 must make) are done (K8, K9 DONE; D-171). Fix in place by plan change. Saves about 0 to 150 words; corrects facts the runner reads at every cycle.
Constraints: 356 distinct lines are cited, the last at 603. runner/__main__.py, runner/cycle.py and runner/github_env.py cite "BUILD_BRIEF.md lines 205 to 292" as a section pointer, which pins every line of §7. A harness change that re-cites them as "BUILD_BRIEF.md §7" would free §7's uncited lines for in-place shortening (runner/ is protected). Old-brand identifiers (10, for example the `ask-hava-build` environment on line 31) are Casey's external renames (step 5 of docs/reviews/old-brand-switch-plan.md). When: plan change, any time.

### `kit/prompts/TEMPLATE.md`
Size 2,117 words (about 3,605 tokens), pasted into every task prompt. Readers: every worker. Status: locked; owned by T514 (QUEUED). Already planned: T514 adds the digest pointer. Clarity fix 16 adds docs/architecture/ to shared paths.
1. **Line 41, sentence from "`NOTES.md` becomes shared when ..." to "... `//!` comment." (about 65 words):** stale. T437 is DONE and runner/verify.py names NOTES.md, so the 2-line interim cap in the crate CLAUDE.md is dead. Replace it with "`NOTES.md` (append one entry per line; union merge, D-3474)", which the sentence before already says. Saves about 65 words per prompt.
2. **Line 98, "Fix rounds (D-3444 hand-off) likewise end with full smoke until T443 DONE (...); afterward, ...":** T443 is DONE and the marker is present. Keep only "Fix rounds run full smoke only if their fixes touched more than one crate, since `--after` smokes the head." Saves about 25 words per prompt.
3. **Line 82:** "once `app/core/data/brand.json` exists (T291)" is stale (T291 DONE; the file exists), so drop the clause. Re-point "(`docs/constitution.md` banned words)" to docs/spec/wording.md (WORD-003, WORD-020), because constitution item 1 cuts that list. Saves about 8 words.
Constraints: lines 14, 16, 31 and 82 are cited (kit/tasks.json lines 62619 and 36609, hand-offs), so edit in place only, and add or remove no line above 82. Regenerate prompts with `python3 scripts/gen_prompts.py`. `ASKHAVA_*` and `askhava-integration` on lines 41 and 98 are left to T1010. When: fold into T514.

### `docs/governance.md`
Size 3,464 words (about 5,498 tokens). Readers: non-worker sessions at start (§1, and §2 today), T395. Status: locked; read by T395. Already planned: nothing.
1. **Reading path:** after the root CLAUDE.md item 1 change, only §1 (lines 9 to 17) is start reading, and §2 to §10 are reference. No text change; the saving is counted under root CLAUDE.md.
2. **§2, line 28 "Open (E-2): ...":** stale. E-2 was done October 29, 2026: ruleset JSON verified (D-494; risk R-07 closed; build-readiness §4 item 2). Restate as done. Saves about 25 words.
3. **§2, lines 32 and 50, "Reader ... until Claude has its own GitHub identity (E-1)" and "until E-1":** E-1 is done (token and backup_runner on, D-494; BUILD_BRIEF line 213: pushes as the Claude App). Restate each row as enforced or reader without the wait clause. Saves about 20 words.
4. **§2, line 30, reader note "until T267 moves the page states ...":** T267 is DONE and tests/a11y/page_states.ts exists. fixtures.ts is still shared, now for one reasoned `NOT_PAGES` line (TEMPLATE line 41, D-4822; IC-36 is still open). Restate in place. Saves about 40 words.
5. **§1, line 14, "(protected paths today; they join `kit/plan.lock` in the plan change after D-491 ...)":** still not done. kit/plan.lock holds no kit/layers.json, kit/allowed_crates.txt or kit/superseded_decisions.json. Either add them (plan change) or restate the line as "protected paths, not in the lock". Accuracy fix.
6. **Line 1 title "Ask Hava engineering governance":** left to T1010.
Constraints: lines 14, 30, 36 and 53 are cited; edit in place only, and add or remove nothing above line 53. When: plan change.

### `docs/runbook.md`
Size 2,370 words (about 3,618 tokens). Readers: Casey (live operations). Status: owned by T141 (QUEUED). Already planned: nothing.
1. **§9 "Key format and the start check", lines 192 to 205:** the code-line references have drifted. `check_index_keys` is at app/server/src/lib.rs line 1029, not lines 752 to 767. The call in app/server/src/main.rs is at line 64, not 55. app/privacy/src/vault.rs line 985 is now `settle_index_versions`. Name the functions instead of line numbers. A Casey-facing page should not carry code lines; the developer detail belongs in app/privacy/NOTES.md. Update `tests/docs/test_runbook.py` `test_d_5412_1` and `test_d_5412_2`, which pin these strings, in the same change. Saves about 40 words; fixes wrong pointers.
Constraints: no cited lines; lines stay within 80 characters (test_runbook.py). `ASKHAVA_*` (3) left to T1010. When: fold into T141.

### `docs/threat-model.md`
Size 7,446 words (about 10,882 tokens). Readers: T140 audit, war games T234 and T237 to T239. Status: locked; read by 5 queued tasks. Already planned: nothing.
1. **§6 R4, line 190, "To be decided in the `calls` task ...":** stale. It was decided: CALL-005 and CALL-025 require A-level STIR/SHAKEN attestation, and CALL-024 registers the pool for it (D-413). Restate as the mitigation. Accuracy fix; saves about 20 words.
2. **Line 3 review-status history (about 100 words):** shorten in place to "Reviewed at K4 by the October 28, 2026 pre-build audit (D-480)". Saves about 60 words.
Otherwise tight for an audit reference. Old brand: 11 prose ("acts as Ask Hava", "Ask Hava's texting number") and 3 identifiers, left to T1010. Constraints: lines 5 and 18 are cited. When: plan change, before T140 claims.

### `docs/sources.md`
Size 973 words (about 1,546 tokens). Readers: every non-worker session at start. Status: locked. Already planned: nothing. Already tight. It becomes the single full copy of the authority order and superseded values, and receives constitution §2's nine decision rows after line 55 (about +230 words). Constraints: 26 cited lines, the last at 53. When: with the constitution plan change.

### `docs/code-docs.md`
Size 1,632 words (about 2,473 tokens). Readers: every task (listed in reads). Status: locked. Already planned: T499 (done) and clarity fix 3 (line 8 docs/README.md, line 3 brand, the stale T437 interim on line 20). Tight beyond those. Line 44 "Ask Hava is national-ready" is left to T1010. Constraints: lines 3, 20, 42 and 69 are cited; edit in place only.

### `AGENTS.md`
Done on December 16, 2026 (this list's PR): the decision count no longer goes stale, and lines 3 and 59 say D-7316 renames the internal names before T127. Nothing left.
### `docs/owner-guide.md`
Size 1,469 words (about 2,200 tokens). Readers: Casey. Status: owned by T512 and T141 (QUEUED). Already planned: T512 (plain words kept). Already tight; `ASKHAVA_ALERT_EMAIL` (line 44) is left to T1010.

### `docs/build-notes.md`
Size 6,452 words (about 11,858 tokens). Readers: grep by task or ID. Status: owned by T512, T626 and T142 (QUEUED). Already planned: T512 links notes that a crate's NOTES.md now holds. Nothing to add. Its 10 old-brand identifiers are left to T1010.

Group total: about 14,000 words removable of 62,157.

## 2. Architecture and design

### `docs/architecture/harness-checks.md`
Size 3,459 words (about 5,677 tokens at bytes/4). Readers: 20 queued tasks list it in `reads` (T129 to T133, T138, T234, T235, T237 to T239 and more), each loads it whole. Status: read by 20 queued tasks, not owned. Already planned: nothing (D-6761: T512 changes only the index's notes, not the parts; clarity item 16 only moves more bullets in).
1. **Smoke test bullet (line 7, 875 words):** shorten in place to about 200 words: what smoke and the pre-hand-in gate are, when each runs, and the decision IDs. Drop the rest, because the script headers already say it: the scripts/smoke.sh header (purpose, --full, --plan-half), the scripts/prehandin.sh header (quick and extras lists, coverage floor and its 360 s limit, --ally selection and its skip rules, 540 s), and the runner/__main__.py docstrings for hold_red_gate and hand_in_by. Before cutting, check each fact against those files; one the scripts lack stays here, for example PREHANDIN_RED's 30 lines and 3,000 characters and the 2-hold limit. Of the line's 89 names and IDs, 74% are already in those four files. Saves about 650 words.
2. **Plan health bullet (line 13, 764 words):** shorten in place to about 150 words: what the check is for, the runner's `plan_gap` hold, and the decision IDs. Checks (a) to (e), the pinned-list and unowned-user rules, and D-2550 and D-3496 are in scripts/plan_health.py's docstring, which holds 65% of the line's names. Saves about 600 words.
3. **Script-backed bullets (lines 9, 10, 12, 15, 16, 17, 1,071 words in total):** cut each to one or two lines: the script or workflow, its decision IDs, and any fact its file lacks. The source files already hold most of each line's names: scripts/ci_proven.py 81% (line 9) and 69% (line 10); scripts/gen_prompts.py 82% (line 12); twin/gate.py 66% (line 15); scripts/stage_exit.py 70% (line 16); advisory-watch.yml with scripts/advisory_watch.py 95% (line 17). Saves about 650 words.
4. **Preamble (line 3, 44 words):** shorten in place to "Moved verbatim from `docs/architecture.md` section 12 (D-6022)." Line 3 says "Until T885 makes `docs/architecture/` a shared path". That is out of date: T885 is DONE and scripts/validate_tasks.py line 142 already allows the folder. What remains is the plan change of clarity item 16, and that rule belongs once in the index. Saves about 40 words.
Constraints: line 14 is cited (kit/tasks.json, by T909, which is DONE), so items 1 to 4 shorten lines in place and add or remove no line above 14. scripts/*.py and scripts/*.sh are locked, so a fact moves into a docstring only through a plan change; until then it stays here. When: after its 20 queued readers are DONE, or by plan change.

### `docs/architecture.md`
Size 16,242 words (about 29,656 tokens at bytes/4). Readers: almost every task (57 queued tasks list it in `reads`); sections 3 to 6 are locked; section 13 is read by the route tests and the runner. Status: shared and read; sections 3 to 6 are locked (plan change needed). Already planned: T512 compacts sections 7 to 12 only; clarity items 13 (the `<module>/` lines), 16 (section 12 into its parts, the Parts table) and the C-list item on line 1's title and line 36 (to 02-intake).
1. **Pinned lines (plan change, enabler):** kit/tasks.json cites lines 197, 199, 207, 221, 223, 267, 305, 397, 441, 450, 498, 506 and 543 (also 706, past the end). Every citing task (T922, T803, T151, T110, T103, T722, T744, T100, T604, T109, T597, T106, T305) is DONE, and since D-6022 each cited line holds other text: 199 is the T906 bullet, not `reply_to_help`, and 207 is blank. In one plan change, unbacktick those citations or point them at today's homes, so that check_doc_compaction.py stops pinning lines 1 to 543. Fix the stale compliance citations in the same change:
   - docs/compliance/soa.md lines 110 and 119 and docs/compliance/isms-scope.md line 16 cite "366 to 377", which is now the section 11 and 12 stubs. Point them at the environments table, docs/architecture/09-environments.md lines 7 to 14.
   - docs/compliance/asset-data-vendor-inventory.md line 27 cites "370 to 371". Point it at 09-environments.md lines 9 and 10.
   - docs/compliance/reconciliation.md line 67 cites 385, now the T904 runner bullet. Point it at migrations/0021_ops_audit.sql.
   - reconciliation.md line 74 cites "297 to 325". Point it at line 221, the `payments` row.
   Items 2 to 4 wait on this change. Saves 0 words. Fixes 5 citations that are already wrong.
2. **Section 2 notes (lines 192 to 206, 1,096 words):** most of these are one crate's build notes, which D-3620 sends to crate notes. Where each goes:
   - Lines 192 (T296; the same as app/ai/NOTES.md line 61), 193 (T865), 194 (T894), 195 (T893), 197 (T864), 198 (T899), 199 (T906), 200 (T723), 201 (T718), 202 (T719), 203 (T898) and 205 (T895) are about `intake` alone (192 about `ai`). Each has a shorter `(task NNN)` copy in app/intake/NOTES.md (for example lines 359, 430, 370, 410 and 411, 422, 526, 432, 438, 445, 360 and 436), which holds 40% to 100% of its names. Keep the NOTES copy: add the missing facts to that crate's `(task NNN)` lines, then delete the bullet.
   - Line 196 (T866: server, site, intake, businesses) goes to docs/architecture/02-site.md.
   - Line 204 (T849, clock composition) goes to 02-server.md.
   - Line 206 (T579) goes to 02-picks.md. These three are cross-crate wiring, so the part keeps them and the crate notes point to the part.
   The post-T885 plan change would move all 15 into parts verbatim; this item says which copy stays. Saves about 1,096 words from the index, and about 450 net.
3. **Code layout, `tests/` entry (lines 151 to 184, 406 words):** cut it to two lines: "the Rust test-layer crates (integration, security, recovery: package names and layout in `tests/README.md`); every database test uses `#[sqlx::test(migrator = ...)]` (D-481)". Move the rest into tests/README.md's rows for tests/e2e, tests/a11y and tests/mutation: the webserver.ts globalSetup (D-958), the T536, T967 and T970 sentinel files (D-4649, D-6905, D-6933), the a11y page list and widths (D-1238 to D-1241, D-1788, D-2106), the E2e and Ally job setup (T173, D-1282), and the named mutants (T056, D-1285, D-1286). That file (free) already has one row per location. Saves about 370 words from the index.
4. **Code layout, `server/` and `core/` entries (lines 65 to 97, about 400 words):** app/server/NOTES.md and app/core/NOTES.md (plus their CLAUDE.md files) already hold 81% to 92% of these lines' names. Examples: rules_bridge at server NOTES lines 71, 72, 104, 251 and 252; the clock and test-control router at core NOTES line 30. Keep one line per file: the path, its role, and a pointer "(details: `app/server/NOTES.md`)". Move into the NOTES `(owns)` lines the few facts they lack: `JoinSet`, `ReleaseMint`, `sqlx::migrate!`, and D-742. Saves about 300 words.
5. **Section 12 product bullets (lines 387 to 390 and 393 to 395, 644 words):** these are product notes, not harness notes, so clarity item 16's "into harness-runner.md and harness-checks.md" is the wrong place for them.
   - 387 (T636, terms line) goes to 02-picks.md, or is cut: app/picks/NOTES.md lines 369 and 371 hold 64% of its names.
   - 388 (T746) and 389 (T936) go to 02-portals.md.
   - 390 (T957, ROC subclass names) goes to app/licensing/NOTES.md (there is no 02-licensing part).
   - 393 (T236) and 394 (T394) go to 02-ai.md; app/ai/NOTES.md lines 62 to 66 already hold part of each.
   - 395 (T685, missed-cards email) goes to 02-businesses.md.
   - Of the harness bullets, 392 (T973, late journeys) goes to harness-checks.md and 391 (T538) to harness-runner.md.
   The moves are already planned, so only about 50 words are new savings (the 387 copy).
6. **Section 8 notes (lines 327 to 354, 2,146 words; T512 owns this cut):** for T512's map:
   - Bullets 333 (T874, 67% in intake NOTES lines 418 and 419), 335 (T875), 340 (T878), 349 (T901, 58%), 351 (T975), 352 (T976) and 353 (T977) are about the `intake` web chat, not the vault flow. Their crate copy is in app/intake/NOTES.md (lines 428, 505, 519, 520 and 531 to 535); keep that copy.
   - Only 329 (T862), 331 (T877), 346 (T993) and 354 (T632) are vault reads; they go to 08-contact-vault.md.
   No new savings counted.
Constraints: sections 3 to 6 stay byte-identical: no cut there, since each cell is the owning copy of a cross-module rule. Section 13 is parsed, so leave it as it is. Items 2 to 4 shift every line above 543, so they wait for item 1, or else shorten in place and keep lines 197 and 199 verbatim. Also make scripts/split_arch_notes.py --check (locked) catch the bullet shape "- Name (T###, D-...)" and the "**As built (T###" and "**Built by T###" paragraphs, and read docs/architecture/*.md as well. Today it sees only "**What T### built" paragraphs in docs/architecture.md, which is why these notes keep coming back. When: plan change (item 1), then after T512 merges.

### `docs/architecture/12-keeping-this-file-true.md`
Size 2,556 words (about 4,476 tokens at bytes/4). Readers: T136, T142 and T512 (`reads`); any task that edits architecture rules. Status: read by T136, T142 and T512 (all QUEUED). Already planned: nothing.
1. **Shared files list (line 8, 183 words):** wrong. It names 10 shared paths, but kit/tasks.json `shared_paths` has about 170, among them every crate's `CLAUDE.md`, `lib.rs`, `api.rs`, `status.rs` and `askama.toml`, plus `app/core/src/settings.rs`, `app/server/src/bin/worker.rs`, `kit/plan.lock` and `kit/prompts/`. Replace the list with "the shared paths are `kit/tasks.json` `shared_paths`, limited to `scripts/validate_tasks.py` `ALLOWED_SHARED` (D-453)", and keep the rest of the bullet. Saves about 60 words.
2. **Plural names bullet (line 18, 76 words):** cut it. app/catalog/NOTES.md lines 48 to 50 say the same, task 521 and D-3881 and D-3945 included (91% of its names). Saves about 75 words.
3. **Code documentation bullet (line 22, 137 words):** this repeats docs/code-docs.md sections 1, 2 and 8: the 8,192-byte guide, NOTES.md, `//!` and `///`, check_code_docs.py, docs/README.md and T171. Keep "Code documentation (D-473, D-3474): the standard is `docs/code-docs.md`; `scripts/split_crate_doc.py` made the D-3474 split and checks it lost nothing." Saves about 105 words.
4. **Build notes bullet (line 23, 245 words):** this repeats docs/code-docs.md section 7 and scripts/split_arch_notes.py's docstring (--check, --strict, --verify, second copies). Keep the first sentence (design, not history; one line per fact in the crate's NOTES.md), the grep command and the D-3620 pointer. Saves about 190 words.
5. **Fix rounds 13, 14 and 15 (lines 14, 16 and 19, 542 words):** task-history narratives ("Fix round 13 adds ..."). Rewrite each as a topic bullet: the catalog files and their checks; trade_kb as the expert brief; the source-code tag. Drop the "(T153)"-style tags, since the `(task NNN)` lines of the named crates' NOTES.md already carry them. Keep every D-number and requirement ID. Saves about 150 words.
6. **Design notes filed under "keeping this file true" (lines 25 to 27, 679 words):**
   - 25 (T031 job timers) is a `jobs` design note. app/jobs/NOTES.md line 41 holds D-807 and `restart_timer`, 69% of its names: keep NOTES and cut this.
   - 26 (performance measurement, T416 to T418) goes to 02-core.md. app/core/NOTES.md lines 12, 14, 30 and 48 hold the db_metrics facts; keep NOTES and move only the targets and the perf test names.
   - 27 (T583 quote-count texts) goes to 02-intake.md, or is cut: app/intake/NOTES.md lines 267 and 347 hold 57%.
   Saves about 680 words from this file, about 350 net.
7. **Preamble (line 3, 44 words):** the same stale T885 sentence as every part. Shorten it to one line. Saves about 40 words.
Constraints: no cited lines. Keep the "(the first bullet of this list)" reference in line 23 true, or reword it if line 7 moves. When: after T512 (which reads it) and T136; free otherwise.

### Small parts: `docs/architecture/02-adapters.md`, `02-ai.md`, `02-businesses.md`, `02-calls.md`, `02-core.md`, `02-jobs.md`, `02-ops.md`, `02-payments.md`, `02-picks.md`, `02-portals.md`, `02-quotes.md`, `02-site.md`, `07-adapters.md`, `09-environments.md`, `10-off-database-records.md`
Size 8,965 words together (largest: 02-portals 1,773, 07-adapters 1,057, 02-businesses 974, 09 718, 02-ops 694). Readers: tasks that list them (02-portals 10, 07 12, 02-payments 9, 02-adapters 9, 02-picks 8, 02-businesses 7; the rest 1 to 4). Status: read by queued tasks, not owned. Already planned: nothing.
1. **Preamble in all 15 (line 3, 44 words each, plus line 5's 18-word "The section 2 notes ... whose first named crate is X" in the 02 parts):** merge into one line, "Section 2 notes on `<crate>`, moved verbatim from `docs/architecture.md` (D-6022).", or "Section N, moved verbatim ..." for 07, 09 and 10. The T885 sentence is stale (T885 is DONE; validate_tasks.py line 142 has the folder). The rule for where new notes go belongs once in the index, and clarity item 16's plan change makes it false anyway. Saves about 800 words.
2. **Build-notes stubs (07-adapters.md line 25, 10-off-database-records.md line 34, 84 words each):** shorten each to "Build notes: `grep -n '(task NNN)' app/*/NOTES.md docs/build-notes.md` (D-3620)." The full text is scripts/split_arch_notes.py `STUB`, which acts only on docs/architecture.md (its `ARCHITECTURE` constant), so these copies have no reader; 12-keeping line 23 says the same. Saves about 140 words.
3. **Notes the crate NOTES already hold (02-ai.md line 7, 104 words; 02-businesses.md line 7, T686, 60 words):** app/ai/NOTES.md holds every name of the AI-008 gate bullet except the `ai::api::` prefixes. app/businesses/NOTES.md lines 334 and 336 hold 73% of T686. Keep NOTES and cut these. Saves about 160 words.
Constraints: no cited lines in these files. Bullets that name 3 or more crates (most of 02-portals, 02-payments, 02-picks and 02-quotes) are cross-crate wiring and stay in the part; the crate NOTES point to them. When: after the queued readers in each file's list are DONE, or by plan change.

### `docs/architecture/02-messaging.md`
Size 1,785 words (about 3,284 tokens at bytes/4). Readers: T379, T659, T678, T735, T792, T793 and T900 (`reads`). Status: read by 7 queued tasks. Already planned: nothing.
1. **Single-crate `messaging` notes (lines 7, 10, 11, 12, 13 and 14: text outbox, inbox, opt-outs and suppression, message log and body cut (T093), HELP (T030), templates; 836 words):** each names only `messaging`. app/messaging/NOTES.md and CLAUDE.md hold every name except fully qualified forms of functions they list by short name (`enqueue`, `receive_inbound`, `on_inbound_text`, `reply_to_help`, `message_log`). Keep NOTES. Before deleting each bullet, add any number or rule NOTES lacks, for example the `sms.send` key derivation inputs. Saves about 836 words.
2. **Preamble (lines 3 and 5):** as in the small parts. Saves about 55 words.
Constraints: no cited lines. Line 8 (T094, 315 words) and line 9 (four crates) are cross-crate and stay. When: after the 7 readers, or now if T509's compaction of messaging NOTES lands first (T509 owns app/messaging/NOTES.md, so the facts merge in there).

### `docs/architecture/02-intake.md`
Size 2,342 words (about 4,329 tokens at bytes/4). Readers: T159, T299, T680, T704, T713, T742, T821, T825, T1000, T1004 and T1006 (`reads`). Status: read by 11 queued tasks. Already planned: clarity C-list moves index line 36 here (it is intake-only too: put it in app/intake/NOTES.md next to the D-6091 line 378 instead).
1. **Notes app/intake/NOTES.md already holds (line 11, T857, 67%; line 15, T745, 69%, checked against NOTES lines 311 and 312, which say more; line 18, T776, 64%; 219 words):** cut them and keep NOTES. Saves about 219 words.
2. **Intake-only notes NOTES lacks (line 10, T181 consent and terms records, 338 words, 13 names missing; line 12, T152, 88 words; line 22, "Known gap, web-turn lock order" D-6062, 61 words):** move each verbatim into app/intake/NOTES.md as `(task 181)`, `(task 152)` and `- [INT-038] (rules)` lines. The known gap may also go in docs/for-casey-review.md. This removes about 487 words from a file 11 tasks read whole (NOTES is grep-only). Saves about 487 words here, 0 net.
3. **Preamble (lines 3 and 5):** shorten line 3 in place; the line count above 9 stays. Saves about 45 words.
Constraints: line 9 is cited by kit/tasks.json (T899, DONE) and docs/handoff/2026-11-29-1430.md, so keep line 9 and everything above it at the same line count. app/intake/NOTES.md is owned by T142 (QUEUED), and T508 already compacted it. When: after T142, or fold into T142's documentation pass.

### `docs/design/DESIGN_SPEC.md`
Size 6,199 words (about 8,973 tokens at bytes/4). Readers: site, portal and email template work (no open task reads or cites it today); tests/a11y/design_tokens.spec.ts parses section 2's table. Status: free. Already planned: nothing.
1. **Sections 10 and 11 (lines 155 to 182, 394 words):** history. Section 10 maps D-451 Plaster-and-brass terms whose files were removed. Section 11 lists the November 12 design pass, whose reasons are in the D-3331 entry and whose results are rules in sections 2 to 7. Section 11 is also out of date: it says cards have "14 px corners", but section 4 line 76 says 20 px (D-4246). Replace both sections with one line: "History: D-451 (Plaster and brass) was replaced by D-3331 (V6); the V5-to-V6 changes and reasons are in that entry." Saves about 370 words.
2. **Spec wording repeated (line 112 WEB-024, 67 words; line 113 WEB-021 and WEB-022 facts, 103 words; line 103 ZIP rules INT-049, CON-025 and INT-022, 89 words):** line 3 says wording and rules come only from docs/spec/. Shorten each in place to the layout facts plus the requirement IDs. Line 112: "(WEB-024: the line follows the texting switch; the template reads it)". Line 113: "WEB-021/WEB-022 facts in that order as labeled rows; one ruled row from 1024 px, stacked on phones (D-4252)". Line 103: "no ZIP field or location control on the home page (INT-049, CON-025, INT-022); the kicker names the market in plain text". Saves about 140 words.
3. **History asides (line 3's rename sentence "The product was called Ask Hava ...", line 70's "(V5 used 10 to 13 px ...; Plaster and brass allowed a 14 px kicker)", line 97 "V5's second concept image ... was dropped"):** cut them; D-3331 keeps them. Saves about 60 words.
Constraints: docs/spec/website.md (locked) cites lines 105, 128, 129, 153 and 154, and DONE tasks' prompts cite lines 42 to 154. Above 154, shorten in place only (items 2 and 3); item 1 is below and free. Keep section 2's table format. When: now.

### `docs/architecture/11-pinned-versions.md`
Size 2,115 words (about 3,477 tokens at bytes/4). Readers: T142 and T512 (`reads`); a task adding a crate. Status: read by T142 and T512. Already planned: nothing.
1. **"Resolution and audit run in this session" (line 73, 299 words):** K4's one-off trial, and out of date. It names one cargo-deny ignore plus T109's second, but deny.toml lines 11 to 13 now hold three (RUSTSEC-2026-0374, -0173, -0620, the last from D-6094). It gives no review date for 0374, while deny.toml says 2027-04-30. Keep "the pins resolved and built on Rust 1.99.0 (401 crates; `docs/audit/rust-skeleton-trial-2026-10-29.md`); `Ci` runs cargo audit and cargo deny on every PR; each ignore, with its reason and review date, is in `deny.toml` and `.cargo/audit.toml`, and npm exceptions are `scripts/npm_audit.py` `EXCEPTIONS` (D-4223)". Saves about 200 words.
2. **CI half of line 71 (from "`Ci` caches the Cargo registry", about 230 words):** move it to harness-checks.md line 14 (Build caches, D-2782, D-3143), which already says the save-only-on-main and 10 GB parts. Move the facts line 14 lacks with it: `SPLIT_TESTS`, five jobs, the 15-minute warm run, D-6075's profile. Saves about 200 words.
3. **Preamble (line 3):** shorten in place. Saves about 40 words.
Constraints: line 71 is cited by kit/tasks.json (T909, DONE), so item 2 needs the citation plan change of architecture.md item 1; items 1 and 3 do not (line 73 is below; line 3 shortens in place). When: item 1 now or after T142; item 2 with that plan change.

### `docs/architecture/08-contact-vault.md`
Size 5,157 words (about 9,174 tokens at bytes/4). Readers: T142, T512, T713 and T742 (`reads`). Status: read by 4 queued tasks. Already planned: nothing. Most of the file is the only copy of the vault design: app/picks/NOTES.md line 202 says "section 8 has the flow", and the `(task NNN)` lines hold 0% to 53% of each paragraph. So it stays, apart from:
1. **Business-side paragraphs (line 35, T373 staff-phone consent per number, 109 words; line 55, T329 business account event emails, 119 words):** these are not homeowner vault flow. Line 35 is already in app/businesses/NOTES.md line 315 (64% of its names): cut it and keep NOTES. Move line 55 to 02-businesses.md. Saves about 230 words from this file, about 110 net.
2. **Preamble (line 3):** as above. Saves about 40 words.
Constraints: no cited lines. The "As built (T###" and "Built by T###" labels are history-shaped but carry design (see architecture.md's constraint on split_arch_notes.py); renaming them saves nothing, so leave them. When: after T713 and T742.

### `docs/architecture/02-server.md`
Size 2,273 words (about 4,578 tokens at bytes/4). Readers: 14 queued tasks (T299, T382, T402, T659, T678, T680, T683, T687, T731, T735, T740, T792 and more). Status: read only. Already planned: nothing. Tight: its long bullets (lines 7, 8, 10 and 18; T241, T051, T301 and T307) are cross-crate wiring that the crate NOTES hold at only 5% to 32%.
1. **Line 19 (T305, server only, 77 words):** app/server/NOTES.md lines 237, 392 and 393 hold 77% of its names. Keep NOTES and cut this, then shorten the preamble (lines 3 and 5). Saves about 120 words.
Constraints: no cited lines. When: after its readers.

Group total: about 9,200 words removable of 50,530.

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
2. **CON-032 (line 36), the rule summary:** keep the citation block (FCC 24-24 … effective November 25, 2026) and everything from "Laftly deliberately exceeds the rule"; replace "The rule: stop, quit, end, … says so and gives other ways to opt out." with "The rule is summarized in `docs/brains/sms-compliance.md` section 3." Why: section 3 of that brain (lines 37 to 50) states the same rule with its sources. First add there the two points it lacks: the DA 26-12 deferral of "revoke all" to January 31, 2027 and "a text that cannot take a reply says so and gives other ways to opt out". (The brain's line 57, section 4, still says WORD-008 starts every text "Ask Hava:"; the current prefix is "Laftly:".) Saves about 110 words.
3. **CON-005 (line 9):** replace "while homeowner texting is live (… Gate C launch date reached), the web chat collects no SMS consent and runs no request; it shows the Laftly number with the SMS disclosures and asks her to text it to continue, and no request opens until she texts in (CON-025); whenever texting is not live (before Gate C, paused or suspended, or web-and-email mode, TXT-021) the web chat runs her request without texts as before, and a consent record it writes never permits a text" with "the web chat's two modes are CON-025's, \"live\" meaning T725's `businesses::api::homeowner_texting_number` answers a number (the switch on, a number configured, texting not paused or suspended, WEB-007, and the Gate C launch date reached)". Why: CON-025 (line 29) states both modes in full and points back to CON-005 only for "live". Keep "so a number is texted only after its own first inbound text". Saves about 65 words.
Constraints: lines cited outside kit/prompts: 9, 11, 14, 17, 20, 22, 25, 26, 29, 35, 36, 38, 39 (items 2 and 3 change the text of cited lines 9 and 36: re-read each citer first). CON-005, CON-025 and CON-032 tasks are all DONE. When: item 1 with the shared plan change; items 2 and 3 after T1010.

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
2. **FEE-036 (line 40):** keep its "$0 fee decision" definition (it is the owner the other four point to: quotes-pick.md item 3, privacy.md item 2, security.md item 2). No cut here.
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
2. **SEC-006 (line 10):** replace the $0-decision definition with "(a recorded $0 fee decision, FEE-036, D-477)", as quotes-pick.md item 3. Saves about 15 words.
Constraints: lines cited outside kit/prompts: 8, 30, 36, 42, 51, 55, 56, 59. SEC-037 (line 41) stays the owner of the business-notice sign-in link exception (privacy.md item 2). When: item 1 with the shared plan change; item 2 after T1010.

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
2. **PRIV-028 (line 32) and PRIV-005 (line 9):** in PRIV-028 cut "whose token starts no session and only offers a button that emails the same person a single-use 15-minute link" and "it is valid 7 days and not revocable singly, only by rotating `ID_SECRET`, D-5231" to "(SEC-037's exception)", keeping the path `/b/sign-in?p=…&j=…&e=…&t=…`, D-1761, D-1825 (5), `Referrer-Policy: no-referrer` and the route-template logging; in PRIV-005 replace the $0-decision definition with "(a recorded $0 fee decision, FEE-036, D-477)". Why: SEC-037 (security.md line 41) owns the link exception word for word; FEE-036 owns the definition. Saves about 50 words.
Constraints: lines cited outside kit/prompts: 8, 9, 11, 14, 24, 28, 33 (item 2 changes cited line 9's text). When: item 1 with the shared plan change; item 2 after T986 merges and after T1010.

### `docs/spec/index.md`
Size 496 words (about 840 tokens). Readers: anyone opening docs/spec (AGENTS.md line 17 and docs/ai-operating-manual.md line 39 point here); not read by trace_spec (SKIP_FILES). Status: locked (plan.lock line 28); no open task reads it. Already planned: nothing.
1. **Checks (lines 19 to 28):** inaccurate: the list gives four checks, but scripts/trace_spec.py (docstring lines 1 to 12, patterns lines 37 to 74) also fails on wording that implies the brand is a contractor (WORD-022) and on banned descriptions such as "connect you with" (WORD-023), excusing the rule lines in WORDING_RULE_IDS and matches ending in a domain (D-3402). Replace the four bullets with "the checks in the docstring of `scripts/trace_spec.py`" plus one line naming WORD-022 and WORD-023, so the list cannot drift again. Saves about 40 words and fixes the omission.
2. **Format, Source bullet (line 15):** replace the restated order of authority ("Order of authority: … then everything else") with "Order of authority: `docs/sources.md` section Order of authority." Why: that section owns the order. Then add one sentence that item 1 of the other files needs: "A `docs/decisions.md:N` citation stands for the decision or owner approval recorded on that line; the owner's words are quoted there, not here." Net saves about 5 words; makes the Source collapse safe.
Constraints: D-161's TERMS-017 note stays; index.md line 3 is cited by D-482 (decisions.md), so keep line 3 where it is. When: in the same plan change as the Source collapse.

### `docs/spec/recurring.md`
Size 346 words (about 710 tokens). Status: locked (plan.lock line 38); read by T687. Already tight: only REC-009 and REC-011 carry an owner quote (about 30 words, apply businesses.md item 1 with the rest).

Group total: about 18,800 words removable of 73,186.

## 4. Crate notes, large crates (intake, portals, payments, server, picks)

### `app/intake/NOTES.md`
Size 23,516 words (about 45,190 tokens at bytes/4). Readers: every intake, server and portals task, by grep on a requirement ID or `(task NNN)`; never read whole. Status: owned by T142, T237, T238, T239 (all QUEUED) and T625 (QUEUED). Already planned: T508 (DONE, map docs/reviews/doc-maps/T508.json) did only in-place wording ("What T### built" shortened); its `left` hands about 180 task-note-into-rules merges (plan row: about 40,965 bytes) and about 4 KB of repeated clauses to T625.
1. **Line pins (whole file, lines 1-534):** T625 cannot do what T508 left while line 534 is cited. The only citations are line 33 (kit/prompts/T508.md, kit/prompts/T570.md, kit/tasks.json goals of T508 and T570, both DONE) and line 534 (T508's goal and prompt, as its "for example" (never N) entry). T508's `left` wrongly lists 74, 130, 228, 302, 328 and 485 as cited too (those numbers are server and portals audit lines; git grep finds no intake citation of them). Plan change (tasks.json is locked): retire the citations in DONE tasks' goals and prompts (plain-text line names), and correct T625's prompt to "cited: 33 and 534 only, both retired". Unlocks the planned merge. Saves about 5,300 words (the plan's 40,965 bytes).
2. **Never entries, three layers (lines 135-150, 237, 292, 321-343, 380-417, 451-534):** each CLAUDE.md bullet points to a named entry (never 76-132, lines 451-534, 57 lines, 1,236 words) that restates the bullet and points with "More: (never X)" to a middle entry (never 25-75, 27 lines, 753 words) that restates and points to the full old entry (never 1-24 or 34-43). Chains (tag@line): 84@459>56@393>23@321; 85@460>44@381>24@322; 86@534>25@323>5@140; 87@461>57@394>6@141; 89@463>58@395>26@324; 90@464>45@382>9@142; 91@465>46@383>27@325>10@143; 93@467>28@326>11@144; 94@468>29@327>12@145-146; 95@469>47@384>30@329-331>13@135-139; 96@470>60@397>31@332; 97@471>61@398>32@333>15@147; 98@472>62@399>33@334; 99@473>63@400>34@335; 101@475>64@401>36@337; 102@476>48@385>20@148; 103@477>65@402>21@149; 104@478>49@386>22@150; 105@479>66@403>37@338; 106@480>67@404>38@339; 109@483>50@387>41@342; 110@484>51@388>42@343; two-step chains 92>59, 100>35, 107>39, 108>40, 111>68, 112>52, 114>53, 115>69 to 118>72, 119>54, 120>55, 121>73, 122>74, 123>75. Do: retag the deepest full entry with the named tag (it stays its own line, as the plan requires), fold any extra words of the middle and named restatements into it, delete those restatement lines and their "More:" pointers. Check chain 95: line 331 points (never 30) to (never 13), a five-line grab-bag (lines 135-139) about the card step, not CLOSE; repoint to the CLOSE entry. Line 380 (never 43) is reachable from no bullet; keep as is (D-5080 says why). Saves about 1,600 words.
3. **Stale "not yet" clauses (lines 3, 6, 7, 8, 33, 157-159, 182, 232; check 49 and 200):** line 7 says `approved_card` has "no caller until the D-999 dispatcher and the card sender": app/intake/src/cards_out.rs line 275 calls it. Line 8 "Not here yet: the dispatcher ... (no owning task yet)" and lines 3 and 6 "not yet wired into the conversation": T241 wired the dispatcher (line 159 says so; T241 DONE). Line 159 "until T241 merges, no inbound text reaches them": T241 DONE, cut the clause. Line 33 "close_from_page waits for the page route": app/portals/src/quote_page.rs line 549 calls it (fix after item 1 retires the pin). Line 182 "later tasks'" T094, T052, T054 are DONE: present tense. Line 232 "for T040 to put" and "T040 joins it": T040 DONE: present tense. Lines 49 and 200 "until T383" (T383 DONE; app/intake/src/photos.rs line 136 still says "until T383"): read T383's change; if the photo texts are still fixed in `TEXTS`, keep "fixed in `TEXTS` (D-2871)" and drop "until T383" in the notes and the code comment. Saves about 250 words and removes wrong statements.
4. **(purpose) lines 2-8 (371 words):** a per-task history ("T181 added ... T152 added ...") whose facts sit again in each task's `(task NNN)` lines (11 of the 20 tasks named have their own lines). Keep one purpose line (the crate's job) plus one clause per task that has no task line (T152, T040, T042, T054, T156, T251, T208, T162 checked: grep each); move the rest's D-numbers into the matching task line. Saves about 250 words.
5. **Cross-reference lines 151, 152, 183, 195-197, 203-209, 221-223, 229 (17 lines, 316 words):** "T184's note is in `app/quotes/NOTES.md`:" before the grep command repeats the path the grep names. Cut to server's form ("cross-reference (D-3620): T184: `grep -n '(task 184)' app/quotes/NOTES.md`."). Saves about 70 words.
6. **Run commands (21 places, 225 words), e.g. "`cargo test -p askhava-integration --test web_chat`" after `tests/integration/tests/web_chat.rs`:** tests/README.md lines 7-9 give the command for every test location, so the file name alone suffices. Needs a plan change: scripts/check_doc_compaction.py counts backticked text as a fact, so dropping these fails the map check unless D-entry and script exempt derived `cargo test` commands. Saves about 200 words.
Constraints: last cited line 534 (33 and 534 until item 1's plan change); 128 (never N) lines keep their tags; every `(task NNN)` tag stays; merged lines at most 600 characters. No material overlap with docs/architecture/02-intake.md (best 4-gram overlap 16%, bullet 7 vs lines 305-306). When: after T237 to T239 and T142; items 1 and 6 need a plan change first; then T625.

### `app/server/NOTES.md`
Size 16,574 words (about 33,100 tokens). Readers: every server task (all routes and handler registration live here), by grep. Status: owned by T142, T237, T238, T239 (QUEUED). Already planned: T628 (DONE, map T628.json) cut 4,522 bytes in place; its `left` says the 235 task-note merges (about 18.7 KB) were not done, with no taker: T625 covers only payments, portals and intake, and T626 only lists other crates' leftovers.
1. **No taker and line pins (lines 1-400):** docs/audits/phase1-audit.md cites lines 304 (P3-11) and 400 (P3-12), so nothing may be added or removed before 400. Plan change: add `app/server/NOTES.md` to T625 (or a new phase-2 task) and retire the audit citations (see payments item 1 for the one rule that serves all five files). Unlocks T628's left merges. Saves about 2,400 words.
2. **Misnumbered and repeated never entries (lines 335-343, 368-372; plus 134, 138, 256, 259):** app/server/CLAUDE.md numbers (never 18) sign-up limit, 19 sign-up identity, 20 sign-up email, 23 route wiring, 24 your numbers, 26 dialed status, 10 start-up errors. Lines 335-342 carry the wrong tags and repeat later lines: 335 and 336 (tagged 24) repeat 358 (never 18); 337, 338 and 371 (tagged 29) repeat 362 (never 23); 339 and 369 (tagged 30) repeat 363 (never 24); 340 (tagged 26) repeats 360 (never 20); 341 (tagged 3) repeats 351 (never 26); 342 (tagged 16, no such bullet) repeats 354 (never 10); 372 (tagged 8, no such bullet) belongs beside CLAUDE.md line 14, which has no pointer. Also 368 repeats 361 (never 21); 259 repeats 361's last clause; 256 repeats 359; 134 repeats 355; 138 repeats 357. Fold any extra words into the correctly tagged line, delete the rest; give 372 a pointer from the CLAUDE.md bullet or retag it. Saves about 250 words and stops `grep '(never 24)'` returning sign-up lines.
3. **One-clause never lines with repeated 4-5 ID tags:** (never 25) lines 322-326, (never 19) 255-257, (never 4) 125-129, (never 5) 130-132, (never 21) 258-260: join each run into lines of at most 600 characters (one tag each). Saves about 80 words.
4. **Stale gap clauses (lines 171, 262, 304, 328, 400):** 262 "Section 13 row GET /b/jobs/{j} waits on T666": T666 DONE and docs/architecture.md section 13 lists the row as `yes`. 304 "business number stays None until T526": T526 merged and lib.rs passes it (audit P3-11). 400 "until T849": T849 did not change `rerun` (audit P3-12); say "rerun passes its now() for both (D-5854)". 328 "until T544's team page": T544 is DONE but the code still returns to /b (audit P3-13, a code fix); say "returns to /b (P3-13 open)". 171 "Not built: the job's own move ...": verify against jobs and picks code. 304 and 400 need item 1's citation retirement first. Saves about 60 words; fixes four wrong statements.
5. **Run commands (27 places, 162 words):** as intake item 6. Saves about 140 words.
Constraints: last cited line 400; 65 (never N) lines keep their own lines and tags (named ones); cross-reference lines already in the short form. No material overlap with docs/architecture/02-server.md (best 34%, bullet 14 vs line 395). When: after T142 and the war games, with the plan change in item 1.

### `app/portals/NOTES.md`
Size 20,818 words (about 41,330 tokens). Readers: every portals and server route task, by grep. Status: owned by T142, T237, T238, T239, T507, T625 (QUEUED). Already planned: T507 merges 222 task-note lines into rules or owns lines (about 35,698 bytes), then T625 takes phase-2 notes and T507's `left`.
1. **Line pins (lines 1-277):** docs/audits/phase1-audit.md cites lines 92, 174, 177, 228 and 277 (P3-07, P3-08), so T507 cannot remove task lines 228-277 or anything above; the plan row does not mention this. Same citation-retirement plan change as payments item 1. Unlocks the planned merge for lines 2-277.
2. **"(not served yet)" in owns lines 26, 36, 40, 41, 43, 49, 51, 54, 58, 63 and line 277:** every route is now served by `server`: SERVICE_AREA_ROUTE (business_signup.rs), NOTICE_SETTINGS_ROUTE, COMPLAINT_REPLY_ROUTE, JOB_RELEASE_ROUTE, EMERGENCY_SWITCH_ROUTE and the notice log (business_portal.rs), SHARED_INBOX_ROUTE and SERVICE_AREA_SETTINGS_ROUTE (business_settings_routes.rs), TEXTS_OFF_ROUTE and DATA_CODE_ROUTE (homeowner_portal.rs), ACTION_ROUTE (action_links.rs line 205). Drop each "(not served yet)" and line 63's "No route is served yet."; then lines 327 ("`ACTION_ROUTE`'s 'not served yet' no longer...") and 470 ("`business_left.rs`' 'not ...'"), which exist only to correct them, fold away. Saves about 120 words; fixes 11 wrong statements.
3. **Done change recipes (lines 167-169, 174, 177-180):** "Serve business sign-in", "Serve the homeowner portal" and "Serve owner sign-in" are one-time wiring steps already done (server's business_portal.rs, homeowner_portal.rs, owner_signin.rs); line 174 is T187's code step (DONE, audit P3-07). Keep the general clauses as rule lines: "Sign a person in: start_session(...) with that realm's lifetime" (178), "every pause, refund and release handler calls owner_power first" (180), "always with_device_codes" (167; check it is not already a rules line near 233), the PAGE_STATES row rule (169). Saves about 200 words.
4. **(purpose) lines 2-8 (417 words):** task history repeated in task lines (21 of 24 tasks named have their own lines); line 7 "Not here yet" is stale (the Confirm code step is T187's, DONE; action, owner and homeowner routes are served). Keep one purpose line plus clauses for tasks without task lines. Saves about 300 words.
5. **Other stale clauses (lines 92, 230, 233, 259, 270):** 92 and 233 "until T187 (adds the code step and the stored pick)": T187 DONE; 92 per audit P3-07 "without code keys" (cited, needs item 1). 230 "Verify, the vault contact read and the stored page pick are not wired yet": T187 wired them; verify and cut. 270 "Not wired yet: the owner routes and owner_signin.html": served by app/server/src/owner_signin.rs. 259 "Not built here: ... Spanish page ...": verify each clause against T246's successors. Leave 315 (the Confirm route still calls confirm_page_with_tier with None, so it is accurate). Saves about 150 words.
6. **Cross-reference lines 236, 237, 249, 250, 260-266, 272, 273, 281-284, 288-300, 308, 316 (32 lines, 690 words):** long form "the build note of T193 is in `app/businesses/NOTES.md`:" before a grep that names the same path. Cut to server's form. Saves about 300 words.
7. **Never tags written twice (214 and 503 never 3; 215-216, 428, 504 never 4; 217-219, 441 never 8; 220-221, 429, 505 never 12; 222-223, 443 never 14; 224-227, 506 never 15; 354, 442 never 11; 432/507, 433/508, 434/509, 437/510, 438/511):** lines 503-511 restate the CLAUDE.md bullets with the same test path the earlier line names. Join each tag's lines into lines of at most 600 characters; drop restated bullet text. Line 501 (never 39) repeats app/server/CLAUDE.md line 39 word for word (see that file). Saves about 120 words.
8. **Run commands (32 places, 268 words):** as intake item 6. Saves about 240 words.
Constraints: last cited line 277; 58 (never N) lines keep their tags; T507 runs first and should do items 2-6 in the same pass if the plan change lands before it claims. When: before T507 claims (plan change), else T625.

### `app/payments/NOTES.md`
Size 17,674 words (about 34,150 tokens). Readers: every money task (payments, picks, server's Stripe routes), by grep. Status: owned by T142, T237, T238, T239, T507, T625 (QUEUED). Already planned: T507 merges 179 task-note lines (about 30,165 bytes); the plan row assumes "nothing added or removed before line 227 (D-6762)".
1. **The pin is line 410, not 227:** T507's own goal (kit/tasks.json) and kit/prompts/T507.md cite payments NOTES line 410 (as a backticked path and line) as their example (never N) entry, and other files cite 76, 79, 86 (T587, DONE), 123, 128, 130, 167 (both phase-1 audits), 227 (T132, QUEUED), 262 and 308 (docs/handoff/pf-2026-11-26 report). Per scripts/check_doc_compaction.py known limit 1, nothing may move above line 410 of 420, so T507 would end like T508 and T628 (in-place trims only). Plan change before T507 claims: reword T507's goal and prompt example to plain text ("the (never 7) entry"); one rule for all crate notes: citations inside docs/audits/, docs/handoff/ reports and DONE tasks' goals and prompts are history read at their base SHA and stop pinning (add them to CITE_EXCLUDES in scripts/check_doc_compaction.py, with its D-entry). Line 227 stays pinned until T132 merges. Unlocks the planned 30 KB here and the intake, portals and server merges.
2. **Done wiring recipes (change lines 161-165, 169-170; 246 words):** "Wire the release" (162), "Register the charge handlers once server builds a Stripe client" (163), "Wire the receipt" (165: app/payments/src/charge.rs line 743 calls queue_receipt), "Register the late-success refund" and "Register the reconcile" (169-170): app/server/src/payment_jobs.rs lines 18-35 register CHECK_KIND, TIMER_KIND, LATE_KIND, RECONCILE_KIND and REFUND_CHECK_KIND; line 161 already says the webhook route is wired. Keep 164's "add an event type" recipe and 172 (EntryKind::RefundReversal still absent, accurate). Saves about 180 words.
3. **(purpose) lines 2-11 (535 words):** lines 2-10 are task history whose D-numbers repeat in the task lines (18 of 24 tasks have their own); line 11 "Not here yet" is mostly stale (handler and RECONCILE_KIND registration done, item 2; the SetupIntent and PaymentIntent adapter calls, descriptor and evidence call stay T132's). Keep one purpose line and line 11's T132 clauses. Lines 3 and 4 are fixtures by name in tests/test_crate_notes.py lines 54 and 122-123: check that test still reads its own sample, not this file, before changing them. Saves about 350 words.
4. **Stale task-note gap clauses (lines 234, 273, 288, 299, 315, 323, 324):** 234 "server registration of REFUND_CHECK_KIND (T132)": registered (payment_jobs.rs line 32). 288 "keep the four-privilege default until T250": T250 DONE, state the narrowed grants. 299 "Not wired yet: the picks caller (T191) and the handler's registration": both done (LATE_KIND registered; T191 DONE). 324 "Not wired yet: the worker tasks at 24-96 hours and the Stripe webhook dispatch (T132)": dispatch is T259's (line 238), the steps T281's (DONE); verify and cut. 273, 315, 323: verify each "Not wired"/"Not built" clause against server's registrations. Saves about 150 words.
5. **Rules lines restated by task lines (examples 65/251, 116-117/282-283, 126/303, 129/312, 149/350):** the plan's requirement-ID merge covers these; listed so T507 confirms them as merges (the task line folds into the rules line before 227, which only lengthens it in place).
6. **Cross-reference lines 226, 242-244, 278, 317, 327-329, 338, 343-345, 369, 375, 376 (16 lines, 343 words):** long form; cut to server's form. Saves about 150 words.
7. **Run commands (34 places, 318 words):** as intake item 6. Saves about 280 words.
Constraints: last cited line 410 today (227 after item 1, until T132 merges); (never 7) line 410 and (never 14) lines 215-216 named by CLAUDE.md; (never 16) spans nine lines 217-225 (join to at most 600 characters each). No material overlap with docs/architecture/02-payments.md (best 11%). When: plan change before T507 claims.

### `app/picks/NOTES.md`
Size 14,899 words (about 28,820 tokens). Readers: picks, portals, payments and server tasks, by grep. Status: owned by T142, T237, T238, T239, T627 (QUEUED). Already planned: T627 merges 169 task-note lines (about 26,637 bytes); only line 84 is cited (both phase-1 audits), so the merge is not blocked.
1. **Stale gap clauses (purpose 4; owns 19, 22, 23, 30, 50; task lines 165, 181, 186, 192, 197, 203, 210, 223, 241; rules 84):** 4 "Not here yet: the callers of check_at_pick, check_at_confirm and notice_sent": called from picks handlers.rs, confirm.rs and app/server/src/lib.rs. 181 "Not wired yet: the ReleaseSink in server": server has release_sink.rs (server CLAUDE.md line 7). 165 "Not wired yet: the inbound dispatcher (D-999), the page route (T055)": T241 and T055 DONE. 84 (cited) "the signed {link} and the contact-to-pick check are not built (D-1565)": verify, reword only after the audit citation is retired. 186, 192, 197, 210, 223, 241 and the owns lines: check each "Not wired yet"/"No caller yet" clause by grepping its function's callers; cut the ones now called. Saves about 300 words.
2. **"until T441" (lines 294, 295):** T441 DONE ("pick forms carry the business it was shown for"), yet app/picks/src/service.rs lines 263, 321, 595, 881 and 884 still say "until T441". Read T441's change: if quote_number is still the page place, say so with D-3999 and drop "until T441" here and in the code comments; if T441 moved it, rewrite both lines. Fixes two possibly wrong statements.
3. **(purpose) lines 2-5 (230 words):** history repeated in task lines (7 of 8 tasks named have their own). Keep one purpose line. Saves about 120 words.
4. **Cross-reference lines 156, 166, 175, 187, 193, 198, 199, 204, 205, 211-216, 224, 236, 244-246, 251, 277, 278 (23 lines, 497 words):** long form; cut to server's form. Saves about 200 words.
5. **Same never tag split over lines (12: 148, 149, 360; 16: 150, 151; 17: 152, 153, 358; 18: 154, 155, 362; 11: 306, 307; 14: 308, 361; 20: 343, 359; 25: 352, 353):** join each into lines of at most 600 characters. Saves about 60 words.
6. **Run commands (29 places, 211 words):** as intake item 6. Saves about 190 words.
Constraints: last cited line 84; 30 (never N) lines keep their tags; T627 should do items 1, 3, 4, 5 in its own pass (same file, no pin). No material overlap with docs/architecture/02-picks.md (best 13%). When: in T627, or after it.

### `app/server/CLAUDE.md`
Size 893 words (about 1,740 tokens). Readers: every session that touches server (auto-loaded). Status: owned by T142, T237-T239 (app/). Already planned: T628 left it unchanged.
1. **Line 39 (PRIV-031 download, 60 words):** repeats app/portals/NOTES.md line 501 (never 39) word for word; portals' guide already has the short bullet (portals CLAUDE.md line 42). Cut to "PRIV-031: her own download only: `tests/integration/tests/conversation_email_download.rs`. More: `(never 39)` in app/portals/NOTES.md." Saves about 35 words.
2. **Line 43:** a Never-break bullet (SEC-042, D-5989, D-6532, upload route) stands after the `## Detail` paragraph; move it up into `## Never break` (after line 39, below the cited lines 29 and 32, so no cited number shifts).
3. **Clipped bullets, lines 12, 16, 19, 24-26, 30, 34:** cut mid-sentence before ", Guarded by" or ", More:"; line 19 now reads "the layers, innermost first, are `catch_panic`," which states a false order. Restore each as one whole short clause from its (never N) entry (never 12 lists the order). Fixes a misleading line; no saving.
4. **Line 29 (cited, audit P3-09):** names `health.rs`; no app/server/src/health.rs exists; the guard is tests/integration/tests/health.rs. Fix with the citation retirement (payments item 1).
Constraints: lines 29 and 32 cited (audit, T628); D-5080 trim limit. When: after T142 and the war games.

### `app/payments/CLAUDE.md`
Size 955 words (about 1,800 tokens). Readers: auto-loaded for payments work. Status: owned by T142, T237-T239, T507. Already planned: T507 "only lines its notes repeat".
1. **Purpose, line 4 (about 35 words of history):** "T225 built its first part ... T058 added the introduction fee" repeats NOTES lines 2-10 and task lines; keep "The layer-3 crate through which all money moves (FEE-032, docs/architecture.md section 3)." Saves about 30 words (fold into T507).
Constraints: lines 9 and 17 cited (audits, T587). Otherwise tight.

### `app/picks/CLAUDE.md`
Size 727 words (about 1,430 tokens). Status: owned by T142, T237-T239, T627. Already planned: T627 "only lines its notes repeat".
1. **Line 29 (cited by both phase-1 audits, P1-02):** "PICK-053: `tier_and_visit_pick`" has no invariant or guard; the audit gives the replacement text. Apply it once the audit citation is retired (payments item 1). No saving; fixes an empty rule. Otherwise tight.

### `app/portals/CLAUDE.md`
Size 604 words (about 1,270 tokens). Status: owned by T142, T237-T239, T507. Already tight. Line 21 (cited, audit P3-06) names no guarding test and none exists: needs the code-side source check the audit names, not a doc cut.

### `app/intake/CLAUDE.md`
Size 817 words (about 1,500 tokens). Status: owned by T142, T237-T239, T625. Already tight; lines 16 and 27 cited (T856, T857, T886, PF-T801 review). Its bullets are the head of intake NOTES item 2's chains; keep their (never 76-132) pointers when the chains collapse.

Group total: about 14,200 words removable of 97,477.

## 5. Crate notes, other crates

Patterns that recur below (each file block gives its own lines and counts):
- **P1 cross-reference lines** (`(task NNN) cross-reference (D-3620): the build note of TNNN is in X: grep -n '(task NNN)' X`): about 21 words each; the path is written twice. Shorten to `- [IDS] (task NNN) note in X (D-3620).` Keep the IDs, the task tag, the path and D-3620. All 155 pointers checked: none broken, none points at its own file. Saves about 10 words a line.
- **P2 run commands**: `cargo test -p askhava-integration --test <file>` (or `-p askhava-security --test`, or `-p askhava-<crate>` alone) after a test file's name repeats tests/README.md lines 8-11, which give the command for each test folder. Drop the command when it only runs the named file. Keep commands with a filter (`tests::clock`, `--lib links::tests`) or extra flags.
- **P3 generic (change) lines**: "After changing a query: `sqlx migrate run`, then `cargo sqlx prepare ...`" repeats docs/brains/rust-production.md R8 and docs/brains/postgres-operations.md item 13. The migration recipe is said in full once in app/core/NOTES.md lines 59-60 (core owns migrations). "Run clippy, `cargo fmt --all --check`, `bash scripts/smoke.sh`" repeats the root CLAUDE.md Quality section. Cut these lines in each crate. Keep only a crate-specific first line (for example `-- ops (T###)`) and point to core NOTES lines 59-60.
- **P4 line-1 title**: `# <crate> notes (D-3474): one entry per line, ...; grep by ID, never read whole; add yours at the end, one line each.` (26 words) repeats docs/code-docs.md section 2 and the crate CLAUDE.md `## Detail`. Shorten to `# <crate> notes (D-3474; format: docs/code-docs.md section 2)`. Line 1 is cited nowhere. Saves 14 words a file.
- **P5 `## Detail` paragraph**: the same 66 words in all 14 crate CLAUDE.md files, loaded automatically in every session that touches the crate. Replace with one line: "`app/<crate>/NOTES.md`: one entry per line; grep it by requirement ID, file or word, never read it whole; append yours (`docs/code-docs.md` section 2)." check_code_docs.py needs only the heading. It is the last section, below every cited line. Saves about 45 words a file.
- **P6 (purpose) task histories**: "T### added ..." sentences that repeat the first line of the same task's `**What T### built**` note in the same file. Cut the sentence when that note exists. Otherwise move it to the end as a `(task NNN)` line, keeping its IDs.
- **P7 stale "No caller yet / Not here yet / Not wired yet / until T###" clauses**: each one listed below was checked against the code on aa1607d83. Replace the clause with the current fact or drop it.
- **Pinning**: these files' cited lines are pinned by docs/audits/phase1-audit*.md, which are dated evidence. The pinned lines are quotes NOTES 56, 61, 261; jobs NOTES 55; site NOTES 35; core NOTES 74; ops NOTES 2; and CLAUDE adapters 4, 11; ai 12; businesses 19, 26, 28; catalog 7; jobs 4, 23; licensing 13; ops 4, 12, 16; recovery 4, 10. Under scripts/check_doc_compaction.py, nothing above a pinned line may be added or removed. Two ways to work with this. (a) A plan change with its own decision adds `docs/audits/` to CITE_EXCLUDES, as D-6751 and D-6770 did for the decision log and drafts. (b) Above a pinned line, empty a merged-away line in place: check_code_docs.py accepts blank NOTES lines, and the compaction check passes a blank line. Option (a) frees most of quotes, which is otherwise frozen through line 261.

### `app/businesses/NOTES.md`
Size 14,237 words (about 28,590 tokens at bytes/4). Readers: grep by requirement ID during businesses work. Status: owned by T627 (queued) and also by T626 (queued; its files list app/businesses/NOTES.md), so two queued tasks own this file and the plan should give it to one of them. Already planned: T627 merges 189 task-note lines into rules and owns lines; one fact per entry; budget 93 KB.
1. **Wrong ID tags, lines 30-46 and 65-74:** fix these tags before T627 merges, because T627 merges lines by the IDs they share. Lines 32 and 34-46 carry the complaint IDs `[BIZ-011 BIZ-012 OPS-005 BIZ-029]`, but they describe capability, links, leaving, service area and public names. Lines 65, 67, 69, 70, 72 and 74 carry `[BIZ-004 BIZ-049 LIC-043 CARD-001]`, but they describe the base ZIP, reapply and lift_no_cover. Retag each line with the IDs its text applies, or `-`. Why: a grep for BIZ-011 returns 13 unrelated lines, and T627 would merge by these wrong IDs. Saves 0 words; fixes an inaccuracy.
2. **P1, lines 166-297 (26 lines, 562 words):** shorten each line (for example 166, 173, 203, 209-211). Saves about 280.
3. **P6, purpose lines 2-6 (225 words):** 10 of the 12 tasks named there (T220, T182, T081, T083, T196, T085, T149, T150, T232 and one more) have their own `**What T### built**` line. Cut those sentences. Move T082 and T248 to the end as `(task 082)` and `(task 248)` lines; line 2 and the others stay as one short purpose sentence. Saves about 180.
4. **P2, (tests) lines 134-150 and 155 (28 commands):** drop the `run cargo test -p askhava-integration --test X` commands. Keep `--lib links::tests` (line 138) and the `tests::...` filters (147-149). Saves about 150.
5. **Stale (change) to-dos, lines 118, 124 and 125:**
   - Line 118 says "the complaint intake route calls `record_complaint`". portals/src/business_portal.rs calls it.
   - Line 124 says pass `AccountMailer` in `server::register_business_handlers`. Server lib.rs handles `WELCOME_KIND`, and CLAUDE.md line 27 says the handlers are registered.
   - Line 125 says "the inbound route calls `phone_stopped` ... `auto_reply_due`". server/src/inbound_text.rs calls both.

   Cut the done parts. Keep the still-open clauses: ReplyFacts moving into messaging (D-1723), and the open sender lines. Saves about 100.
6. **Stale gap, line 66 ("Known gaps (D-2508): the card send does not yet read `capabilities` ... matching by BIZ-058's radius (T249)"):** false now. quotes/src/card_pool.rs imports `capabilities` and `capable_pool`, and T249's radius matching is built (quotes NOTES line 230). Cut both clauses and keep "no portal page changes the answers later" if it is still true. Saves about 25.
7. **Cross-crate repeat, lines 286-287 (task 372):** these restate licensing's `class_changes` owns entries (app/licensing/NOTES.md lines 18-19) almost word for word. Keep the businesses half (`license_reapply.rs`, the 7 a.m. task) and point to licensing NOTES lines 18-19 for `roc_lists`, `class_changes`, `bound_businesses` and `latest_check_active`. Saves about 70.
8. **P3, line 133:** cut the sqlx line. **P4, line 1:** shorten. Saves about 30.
Constraints: lines 44 and 222 are cited (kit/prompts/T601.md, T627.md, T659.md; a pf-2026-11-26 report). Nothing may be added or removed before line 222 (D-6762), so items 1-6 and 8 are in-place edits or emptied lines. Item 7 is below 222 and is free. Keep the 17 `(never N)` lines. When: with T627 (and take T626's ownership off the file first), after T659 and T636.

### `app/quotes/NOTES.md`
Size 10,785 words (about 20,846 tokens). Readers: grep by ID during quotes work. Status: owned by T509 (queued). Already planned: T509 merges 137 task-note lines; budget 70 KB.
1. **Pin, lines 56, 61 and 261:** docs/audits/phase1-audit.md and phase1-audit-part-1.md cite them, so nothing may be added or removed through line 261 of 279. T509's planned merges cannot happen unless the Pinning item (a) is done, or the merged-away lines are emptied in place. The plan row lists the 3 cited lines but not this consequence. It needs a plan change (a) or the blank-line method.
2. **Wrong ID tags, lines 27-34:** `[BIZ-051 PICK-051]` is on formats.rs, notes.rs, the 0157 migration, update_texts.rs and quote_facts.rs, though only line 29 (business_left) is about BIZ-051 and PICK-051. Retag before T509 merges by ID. Fixes an inaccuracy.
3. **P6, purpose lines 2-7 (347 words):** 10 of the 14 tasks named have `**What T### built**` lines (T184, T045, T046, T047, T213, T091, T164, T384, T406, T249). Cut those sentences. Move T185, T186, T247 and T251 to `(task NNN)` lines. Saves about 250.
4. **P1, lines 148-237 (26 lines, 560 words):** shorten. Saves about 280.
5. **P2, lines 109-132 (28 commands):** drop the commands. Saves about 140.
6. **P7 stale clauses:**
   - Lines 25 and 26: "No caller yet (D-1826)" and "No caller yet (T251, D-2203)". `queue_emergency_card` is called by intake/src/cards_out.rs and quotes/src/late_cards.rs.
   - Lines 84 and 222: "No caller yet: T301 stores ... T393 reads". `last_facts` is read by server/src/action_links.rs and `stored_facts` by portals/src/quote_cards.rs; T301 and T393 are DONE.
   - Line 92: "(until T147's provider-accepted count)". T147 is DONE, and `sent_count` (line 25) is the accepted count.
   - Line 193: "Not wired yet (D-2786): ... routes calling `auto_confirm`". portals/src/business_actions.rs and server/src/action_links.rs call it.
   - Line 248: "`page_quotes` keeps arrival order until T441". T441 is DONE, and the page numbers by `shown_numbers` (app/portals/NOTES.md line 342).

   Saves about 70.
7. **Old brand, line 238:** it quotes WORD-014 as "not affiliated with Ask Hava". docs/spec/wording.md line 18 says "Laftly", and the card holds `{brand}`. Write `{brand}` (D-3347). Fixes an inaccuracy.
8. **P3, lines 103 (sqlx part) and 114:** line 114 repeats line 103's prepare command and core's migration recipe. Keep line 103's "never add an expiry" clause. **P4, line 1.** Saves about 45.
Constraints: lines 56, 61 and 261 are pinned (audits). Keep the 4 `(never N)` lines. When: with T509, after T942, T944 and T949. Item 1 needs a plan change before T509 if the full merge is wanted.

### `app/messaging/NOTES.md`
Size 13,153 words (about 25,687 tokens). Readers: grep by ID. Status: owned by T509 (queued). Already planned: T509 merges 143 task-note lines; budget 86 KB; 36 `(never N)` lines keep their own lines.
1. **Copied `## Detail` lines, 318-319 (72 words):** two `(purpose)` lines repeat the CLAUDE.md Detail paragraph inside NOTES.md itself, so they point at their own file. Cut both. Saves 72.
2. **P1, lines 149-230 (22 lines, 472 words):** shorten. Saves about 240.
3. **Wrong ID tags:**
   - Lines 21-27: `[SEC-028]` is on email.rs, receipt_email.rs, mode.rs and mode_state.rs entries.
   - Lines 57-66: `[TXT-011 SEC-018 TXT-009 QH-001]` is on seven outbox-claim continuations that are mostly about TXT-004 and TXT-005-style sends.

   Retag from each line's text before T509 merges. Fixes an inaccuracy.
4. **P7 stale clauses:**
   - Lines 35 and 217: "No caller yet: T357's route". messaging/src/optout.rs calls `queue_optout_confirmation_email`.
   - Line 221: "No caller yet (D-2417)". Line 33 of this file says `intake`'s `run_accepted_quote` calls it, and so does picks/src/settle.rs.
   - Line 31: "no sender wired yet (D-1993)". picks/src/missed_cards_run.rs and open_cards_run.rs call `missed_email_due` and `digest_goes`.
   - Line 197: "Not wired yet: the email path in the worker, the owner-portal pages (T108) and the layout's banner (T101)". email_due.rs exists, and T108 and T101 are DONE.
   - Line 270: "T744's `jobs.final_status` handler is its caller, not yet wired". picks/src/final_status_end.rs calls `expire_job_rows`.
   - Line 3: "Not here yet: ... the email-sending worker handler". That handler is email_due.rs (T470); letters are still absent.

   Saves about 90.
5. **Cross-crate repeat, line 266 ("Retire an index key version"):** the same drill is app/privacy/NOTES.md line 152. Keep it in privacy, which owns `VAULT_INDEX_KEY` rotation, and leave `(change) Retire an index key version: app/privacy/NOTES.md line 152 (D-4748)` here. Saves about 40.
6. **P2, lines 104-139 (21 commands):** drop the commands. Saves about 110.
7. **P6, purpose lines 2-3 and 291:** cut the sentences for T231, T360, T279 and T096, which have their own built lines. T026-T030, T093, T094 and T178 have none, so keep those. Saves about 60.
8. **Self-pointers, lines 292, 295, 301, 302 and 317:** these `(never N)` lines end "More: `(never N)` in NOTES.md.", copied from the CLAUDE bullet and pointing at the line itself. Cut the tail. On line 292, the test name `..._begins_ask_hava` becomes `laftly_*` in the T1010 rename sweep (D-7316); leave that to the sweep. Saves about 30.
9. **P3 line 123; P4 line 1.** Saves about 35.
Constraints: no cited line. Keep all 36 `(never N)` lines. When: with T509.

### `app/calls/NOTES.md`
Size 6,172 words (about 11,741 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 68 task-note lines; budget 39 KB.
1. **Purpose lines 2-5 and 135 (260 words):** two problems.
   - Stale "Not here yet": line 4's who's-calling text (TXT-027) is whos_calling.rs (lines 156 and 162), and its "stored phone approvals (T148)" are built. Line 5's "Not here yet: the stored safety switch (T407)" is safety_switch.rs (line 149), and "read with the switch off until T407" is over.
   - The remaining T076, T077, T078, T079, T262, T390, T080, T378 and T330 sentences have no built lines here. Move them to the end as `(task NNN)` lines, and make line 2 one purpose sentence.

   On line 135, write "the brand number's greeting" for "the Ask Hava number's greeting" (D-3347). Saves about 100.
2. **Superseded gap, line 125:** "Gap: `dial_twiml` does not yet request the dialed leg's status callbacks ... T271 or a harness ...". Line 139 (T271, D-3526) says `dial_twiml` now adds `statusCallback`. Cut the gap sentence. Saves about 35.
3. **Line 25:** "which `picks`' line retry read until T667 (now `pick_has_line`, D-1688)". picks/src/settle.rs reads `pick_has_line` only, so cut the history clause. Saves about 12.
4. **P1, lines 92-134 (10 lines):** shorten. Saves about 110.
5. **P2, lines 70-83 (12 commands):** drop the commands. Saves about 65.
6. **P3 line 69; P4 line 1.** Saves about 30.
Constraints: no cited line. When: with T510, after T662 and T403.

### `app/privacy/NOTES.md`
Size 7,826 words (about 15,030 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 73 task-note lines; budget 46 KB.
1. **Key-rotation recipe in four lines, 73, 141, 143 and 152, plus messaging line 266:** line 143 says it "supersedes NOTES.md's 'Rotate a key' line", which is line 73. Merge 73, 141 and 143 into one `[PRIV-023 PRIV-024] (change) Rotate a key` line covering `rotate_batch`, `rotate_business_batch` and `rotate_photos`, the error-row rule and D-3517. Keep 152 (the index key) as the one home of the messaging drill. Saves about 80.
2. **P1, lines 96-138 (10 lines):** shorten. Saves about 110.
3. **P2, lines 27 and 86-94, and run line 81 (40 words):** line 81 lists four `cargo test` runs that tests/README.md already gives. Cut it. Saves about 90.
4. **Line 174:** "not yet in `vault_readers.rs` READERS" is false. tests/security/tests/vault_readers.rs lines 11 and 29 list both readers. Cut that clause and keep "nor `rotate_batch`" unless that is checked too. Fixes an inaccuracy; saves about 8.
5. **P3 line 75; P4 line 1.** Saves about 30.
Constraints: no cited line. Keep the 22 `(never N)` lines. When: with T510.

### `app/jobs/NOTES.md`
Size 5,509 words (about 10,537 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 69 task-note lines; budget 36 KB; line 108 pinned.
1. **P1, lines 79-131 (17 lines, 363 words):** shorten. Saves about 190.
2. **P2, lines 66-76 (11 commands):** drop the commands. Saves about 60.
3. **P3, lines 62-63:** line 62 is the migration recipe (point to core NOTES lines 59-60) and line 63 is the generic run line. Saves about 35.
4. **P6, purpose lines 2-3:** cut the T247, T097, T230 and T315 sentences, which have built lines. Move T032 and T366 to `(task NNN)` lines. Saves about 40.
5. **P4 line 1.** Saves 14.
Constraints: line 55 is pinned (audits) and line 108 is pinned (kit/prompts/T510.md, T819.md). Nothing may be added or removed through line 108, so items 1-4 are in-place edits or emptied lines. When: with T510.

### `app/licensing/NOTES.md`
Size 6,282 words (about 12,014 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 84 task-note lines; budget 39 KB.
1. **Lines 41 and 101:** "LIC-027 is partial here: the read-back is the ROC's only; other agencies' come with T180" (and "partial until T180") is inaccurate. T180 is DONE and built the live lookup (lines 104-109). `service::read_back` (service.rs lines 246-274) is still ROC-only, and the non-ROC checklist is businesses' `holder_offer` (app/businesses/NOTES.md lines 64 and 258). Write "the read-back is the ROC's only; no task adds other agencies' (D-267)", or name the owning task if the plan has one. Fixes an inaccuracy.
2. **Lines 130 and 140:** "Not wired yet: T302 calls the writers ... builds the source ... calls `signup_record`" is stale. T302 is DONE, and server/src/business_signup.rs calls `signup_record`. Cut it. Saves about 40.
3. **P1, lines 120-142 (7 lines):** shorten. Saves about 75.
4. **P2, lines 79-84:** drop the commands. Keep line 65's `tests::class_` filter. Saves about 30.
5. **P6, purpose line 2 (33 words):** all five tasks have built lines, so cut it to the crate's purpose, or drop it. Saves about 30.
6. **P4 line 1.** Saves 14.
Constraints: no cited line. Keep the `(never 21)` line. When: with T510.

### `app/core/NOTES.md`
Size 4,186 words (about 8,239 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 47 task-note lines; budget 30 KB.
1. **Line 57 ("Add a dependency ... `[workspace.dependencies]` and `kit/allowed_crates.txt` ... a `docs/decisions.md` entry (BUILD_BRIEF.md line 122)"):** repeats root CLAUDE.md, Quality bullet 1 ("New library: docs/decisions.md entry ... and cargo-deny pass"). Keep only the core-specific part (`workspace = true`, `kit/allowed_crates.txt`) and point to the root. Saves about 20.
2. **Line 67 (generic run line):** cut it. Line 60's integration run stays, because it names two specific tests. Lines 59-60 become the single migration recipe that P3 points to. Saves about 15.
3. **P1, lines 81-101 (10 lines):** shorten. Saves about 110.
4. **Purpose line 2:** "T014 derived IDs and webhook dedupe; T291 the brand as data". Neither task has a note here. Move both to `(task 014)` and `(task 291)` lines with their IDs. 0 words saved; it moves history out of the purpose line.
5. **P4 line 1.** Saves 14.
Constraints: line 74 is pinned (audit), so nothing may be added or removed through line 74; items 1, 2 and 4 are in-place edits. Keep the 2 `(never N)` lines. When: with T629, after T132.

### `app/ops/NOTES.md`
Size 2,986 words (about 5,809 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 52 task-note lines; budget 21 KB.
1. **Line 57 vs line 73:** line 57 says "only `payments::handlers::charges_paused` calls it". Line 73 (T408) says server's release_sink.rs and release_hold.rs read it too, and the code agrees. Cut 57's "only ... calls it" clause and keep "texts never read it, D-133". Fixes an inaccuracy; saves about 10.
2. **Line 2 is stale but pinned:** "nothing reads a switch yet" is false; `is_paused` has callers in 17 files outside ops. Line 2 is cited by docs/audits/phase1-audit.md, so its text cannot change without Pinning item (a). Until then, add a correcting `(purpose)` line at the end.
3. **P1, lines 41-51 (11 lines):** shorten. Saves about 120.
4. **P3, lines 27 (prepare part) and 28.** Saves about 30.
5. **P4 line 1.** Saves 14.
Constraints: line 2 is pinned (audit). When: with T629.

### `app/adapters/NOTES.md`
Size 3,179 words (about 6,494 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 34 task-note lines; budget 23 KB; nothing added or removed before line 26 (D-6772).
1. **P1, lines 69-82 (10 lines, including `(kit 8)` on line 80):** shorten. Saves about 110.
2. **P3, line 49 (generic run line).** Saves about 20.
3. **Purpose line 2:** "T018 adds the webhook signature checks" is in the future tense; T018 is DONE. Write "added". Fixes an inaccuracy.
4. **P2 (2 commands); P4 line 1.** Saves about 20.
Constraints: line 26 is cited (kit/prompts/T132.md, T629.md, pf-2026-11-26). When: with T629.

### `app/businesses/CLAUDE.md`
Size 903 words (about 1,804 tokens). Readers: every session that touches the crate, loaded automatically. Status: free. No task's files list it: the plan row assigns it to T627, but T627's files in kit/tasks.json leave it out, so T627 needs the file added to its list. Already planned: T627 cuts only lines its notes repeat.
1. **Purpose, line 4:** "T041 built the account status ... (D-112)" repeats the six `(task 041)` lines in NOTES.md. Keep the first sentence. Saves about 40.
2. **Line 27, stale clause:** "business text sends do not yet check `may_text`" is false. app/messaging/CLAUDE.md line 39 (T573) says a business row is sent only after `may_text`. Cut the clause in place. Saves about 10.
3. **P5, lines 36-37.** Saves about 45.
Constraints: lines 19, 26 and 28 are pinned (audits). Line 27 sits between pinned lines, so edit it in place only. When: any time no businesses task is in flight (docs/code-docs.md section 2), or with T627 once its files include this file.

### `app/core/CLAUDE.md`
Size 769 words (about 1,469 tokens). Readers: loaded automatically. Status: free (plan row: T629; T629's files leave it out). Already planned: T629 cuts only lines its notes repeat.
1. **Line 8:** "No `unsafe`, no `#[allow]` without a reason, functions under 50 lines (workspace `Cargo.toml` and `clippy.toml`, D-585)" repeats root CLAUDE.md, Quality bullet 2. Cut it, or reduce it to the D-585 pointer. Saves about 20.
2. **Purpose, line 4:** "T011 added settings, ... T728 the one compiled-in copy of the homeowner Terms;" ends in ";" where the split cut it. Move the T011, T012 and T013 history to NOTES.md as `(task 011)`, `(task 012)` and `(task 013)` lines (none exist; T728 has one) and end the sentence with ".". Saves about 35.
3. **Line 28 is broken text:** "gets an explicit `GRANT ... Guarded by" is cut mid-backtick. It is cited by kit/prompts/T629.md, so T629 must fix the text and its prompt's citation together, or leave the line alone.
4. **P5, lines 33-34.** Saves about 45.
Constraints: lines 23 and 28 are cited (kit/prompts/T629.md), so items 1 and 2 are in-place edits. When: with T629 once its files include this file.

### `app/catalog/NOTES.md`
Size 1,683 words (about 3,247 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 20 task-note lines; budget 11 KB.
1. **Line 21:** "(the server does not call it yet; D-748 says the first task with a start-up pool calls it)" is stale. server/src/catalog_start.rs calls `load_embedded`. Cut it. Saves about 18.
2. **Purpose line 2:** "Not here yet: the not-offered reply (T043)" is stale; T043 is DONE. Cut that item. Saves about 8.
3. **P1, lines 33-44 (3 lines); P3, lines 23-24; P2; P4.** Saves about 75.
Constraints: no cited line. When: with T629.

### `app/quotes/CLAUDE.md`
Size 770 words (about 1,450 tokens). Readers: loaded automatically. Status: free (plan row: T509; T509's files leave it out). Already planned: T509 cuts only lines its notes repeat.
1. **Purpose, line 4:** the T044 sentence repeats the `(task 044)` notes. Saves about 35.
2. **Line 24, "`page_quotes` keeps arrival order until T441":** stale; T441 is DONE (app/portals/NOTES.md line 342). Cut the clause. Saves about 8.
3. **P5, lines 27-28.** Saves about 45.
Constraints: a citation `app/quotes/CLAUDE.md` line 55 points past this file's 28 lines, so it pins nothing. When: with T509 once its files include this file.

### `app/licensing/CLAUDE.md`
Size 558 words (about 1,305 tokens). Readers: loaded automatically. Status: free (plan row: T510; T510's files leave it out). Already planned: guide lines its notes repeat.
1. **Purpose, line 4:** the T034 sentence repeats the six `(task 034)` notes. Saves about 30.
2. **P5, lines 30-31.** Saves about 45.
Constraints: line 13 is pinned (audit); line 4 may change in place. When: with T510 once its files include this file.

### `app/catalog/CLAUDE.md`
Size 343 words (about 621 tokens). Readers: loaded automatically. Status: free (plan row: T629). Already planned: guide lines its notes repeat.
1. **Purpose, line 4:** move the T021 and T177 sentences to NOTES.md as `(task 021)` and `(task 177)` lines; none exist. Saves about 30.
2. **P5, lines 14-15.** Saves about 45.
Constraints: line 7 is pinned (audit), so item 1 is an in-place edit. When: with T629.

### `app/site/NOTES.md`
Size 4,195 words (about 8,024 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 65 task-note lines; budget 27 KB.
1. **Line 22 vs line 55:** line 22 (T166) lists DM Sans 400/500/700 files as assets. Line 55 (T617) says the variable `dm-sans-latin-wght-normal.woff2` is the only DM Sans file `site.css` names. Make line 22 describe only the Gelasio files and point to line 55. Fixes an inaccuracy; saves about 15.
2. **Line 35, "`texting_on` is passed `false` until T526":** stale, since line 56 (T769) wires it. The line is pinned by docs/audits/phase1-audit.md, so leave it and let line 56 stand as the current fact, unless Pinning item (a) is done.
3. **P2 (5 commands), P1 (line 12), P4 (line 1).** Saves about 50.
Constraints: line 35 is pinned; nothing may be added or removed through line 35. Otherwise tight. When: with T629.

### `app/ai/NOTES.md`
Size 2,242 words (about 4,295 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 11 task-note lines; budget 14 KB.
1. **Purpose line 3:** "T025 adds ..., T163 the AI-019 writer" is in the future tense; both are DONE. Write "added". Fixes an inaccuracy.
2. **P3 line 40; P1 lines 51-57 (2); P4 line 1.** Saves about 60.
Otherwise tight. When: with T629.

### `app/messaging/CLAUDE.md`, `app/privacy/CLAUDE.md`, `app/calls/CLAUDE.md`, `app/jobs/CLAUDE.md`, `app/site/CLAUDE.md`, `app/adapters/CLAUDE.md`, `app/ops/CLAUDE.md`, `app/ai/CLAUDE.md`, `app/recovery/CLAUDE.md`
Sizes 774, 588, 656, 513, 370, 628, 396, 435 and 396 words. Readers: loaded automatically. Status: free; no queued task lists them (the plan rows name T509, T510 and T629). Already planned: guide lines their notes repeat.
1. **P5 in each, the last two lines.** Saves about 45 a file, about 405 in all.
2. **privacy, line 38:** an INT-044 bullet sits after the blank line 37, outside `## Never break` and directly above `## Detail` (line 39). Swap lines 37 and 38 so the bullet joins the list; the line count does not change. Fixes structure.
3. **privacy line 4, jobs line 4 and adapters line 4:** each Purpose ends in ";" where the split cut it ("...(PRIV-003, PRIV-004);", "...T014 quote-page tokens;", "T016 built Twilio texting, voice and Verify;").
   - privacy: end it with ".".
   - jobs and adapters: line 4 is pinned (audits), so leave it.
4. **ops, line 16:** "is read only by `payments`' `charges_paused`" is inaccurate. server's release_sink.rs and release_hold.rs read `safe_mode_on` too (ops NOTES line 73, T408). The line is pinned by docs/audits/phase1-audit.md. Fix it through Pinning item (a), or add a correcting bullet at the end of `## Never break`.
5. **Old brand:** ops line 4 ("Ask Hava's operating records") and recovery line 4 ("keeps Ask Hava recoverable") are both pinned by docs/audits/phase1-audit.md. Write "Laftly's" and "Laftly" (D-3347) once Pinning item (a) is done.

   The `askhava-*` package names and `ASKHAVA_*` keys in all 28 files, and `..._begins_ask_hava` in messaging CLAUDE line 7, belong to the T1010 rename sweep (D-7316). Leave them to it.
Constraints: pinned (audits) are adapters 4 and 11, ai 12, jobs 4 and 23, ops 4, 12 and 16, and recovery 4 and 10. messaging line 7 is cited by kit/prompts/T509.md and T580.md. A citation to jobs line 44 points past the file's 30 lines and pins nothing. When: any time no task writes that crate, or with its compaction task once that task's files include the guide.

### `app/recovery/NOTES.md`
Size 1,329 words. Already tight: no cross-references, no run commands, no stale clauses found. Only P4 (line 1) applies; saves 14.

Group total: about 5,500 words removable of 91,863.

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

