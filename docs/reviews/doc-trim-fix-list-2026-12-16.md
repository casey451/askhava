# Documentation trim list (December 16, 2026)

Companion to `docs/reviews/codebase-clarity-fixes-2026-12-15.md` (structure) and `docs/reviews/doc-efficiency-plan.md` (the D-3856 compaction pass that queued tasks T507 to T514, T551, T552, T625 to T629, T141 and T171 carry out). This list covers what that pass leaves: wording, repetition across files and stale lines in the documents AI sessions read most. It was measured on `main` aa1607d83. Every entry names the file's status; most files are owned or read by queued build tasks, or locked, so the work waits as each entry says.

## What was cut on December 16

No queued or running task reads or owns these, so they were fixed in this list's PR:

- `docs/architecture/harness-runner.md`: regrouped from 28 lines (one of 29,723 characters) into about 180 short bullets under headings, with no fact removed (map `docs/reviews/doc-maps/doc-trim-2026-12-16.json`, checked by `scripts/check_doc_compaction.py`). Its word count did not fall, because nearly every word is an ID, name or rule; the gain is that one fact can be found and read alone. Two stale values are marked with today's: lanes 5 (D-6956) and `crate_cap` 3 (D-4440).
- `docs/twin-warnings.md` items 1 to 3 and `docs/design/DESIGN_SPEC.md` items 1 to 3 (later the same day): shortened in place, with the evidence and history moved verbatim to `docs/reviews/doc-trim/archive/twin-warnings-k5-evidence.md` and `docs/reviews/doc-trim/archive/design-spec-history.md` (map `docs/reviews/doc-maps/doc-trim-2026-12-16b.json`). DESIGN_SPEC lines 70 and 113 are cited and stay as they were, and line 97 stays because no line above line 154 may be removed.
- `AGENTS.md`: the decision count no longer goes stale, and its two "internal names stay on purpose" lines now say D-7316 renames them before T127.

## What the pause applied (December 16 and 17)

Entries in the group files carry no done mark; this section is the record. Each change's map under `docs/reviews/doc-maps/` names the lines it touched.

- Citations by ID (D-7374, D-7378): no task goal pins a line of a crate `NOTES.md` or `CLAUDE.md`; audits and prompts stopped pinning with D-7344 and D-7374.
- Group 1: D-7371 (map `doc-trim-2026-12-16-a.json`), T1013 and T1014 (maps `T1013.json`, `T1014.json`), D-7375 and #2168 (maps `doc-trim-pause-2.json`, `doc-trim-pause-3.json`).
- Group 2: #2169 and #2171 (maps `doc-trim-pause-4.json`, `doc-trim-pause-5.json`), all but `docs/architecture.md` item 6.
- Group 3: D-7343.
- Group 4: #2173 (map `doc-trim-pause-6.json`): intake 3 and 5; server 2 to 4 and its guide 1 to 3; portals 2, 3, 5, 6, 7 in place; payments 2, 4, 6 and its guide; picks 1, 3, 4, 5.
- Group 5: #2174 (map `doc-trim-pause-9.json`): everything but run commands and old-brand words.
- Group 6: D-7376 (test design 1, 3, 5, 6; map `doc-trim-pause-7.json`), D-7377 (brains; map `doc-trim-pause-8.json`), D-7378 (digest 3 and 4).

## What is left, and who takes it

- T507: payments NOTES item 3; portals NOTES item 4 and the line joins of items 2, 3 and 7.
- T625: intake NOTES items 2 and 4, and T507's `left`.
- T627: picks NOTES item 2; the tag of the businesses `api::service_areas` line.
- T512: `docs/architecture.md` item 6 and the Parts table.
- T626: digest item 6 (the sweep clauses).
- T1010 (rename sweep): every old-brand word the entries leave to it.
- T1016: runbook section 9.
- T142: the "until T441" comments in `app/picks/src/service.rs`.
- No taker yet (each needs a plan change): run-command cuts in crate notes and payments-stripe item 3 (harness: the compaction check counts a command as a fact; `scripts/gen_prompts.py`); the server NOTES task-note merges; digest items 2 and 5; test-design items 2 and 4; `docs/brains/operator.md` item 1; the picks, portals and server guide lines the phase-1 audit names (P1-02, P3-06, P3-09).

## How to apply the rest

1. Keep every fact: each file is compacted with a map that passes `python3 scripts/check_doc_compaction.py --map <map> --base $(git merge-base origin/main HEAD)` (docs/code-docs.md section 10).
2. A line another file cites as a path and line number keeps its number and text. Many files below cannot shrink above a pinned line until a plan change retires citations that only finished tasks use (entries say which: docs/architecture.md, app/intake, app/server, app/portals and app/payments NOTES). Do that plan change first, citing IDs instead of line numbers (clarity fix 21). The pause retired those pins (D-7374, D-7378).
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

- Group 1, Start path and process docs: [`docs/reviews/doc-trim/group-1.md`](doc-trim/group-1.md)
- Group 2, Architecture and design: [`docs/reviews/doc-trim/group-2.md`](doc-trim/group-2.md)
- Group 3, Specs: [`docs/reviews/doc-trim/group-3.md`](doc-trim/group-3.md)
- Group 4, Crate notes, large crates (intake, portals, payments, server, picks): [`docs/reviews/doc-trim/group-4.md`](doc-trim/group-4.md)
- Group 5, Crate notes, other crates: [`docs/reviews/doc-trim/group-5.md`](doc-trim/group-5.md)
- Group 6, Brains, test design and the decision log: [`docs/reviews/doc-trim/group-6.md`](doc-trim/group-6.md)
