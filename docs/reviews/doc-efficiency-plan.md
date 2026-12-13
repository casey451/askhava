# Documentation efficiency plan (T498, D-3856)

The per-file plan T499, T507 to T514, T551, T552 and T627 to T629 follow: every upkeep document (root and crate `CLAUDE.md`, `app/*/NOTES.md`, `docs/` except `docs/design/` assets, `docs/spec/` and `docs/catalog/`), measured on `main` 302bb422. At claim, a task re-measures its own files; the numbers here are the plan's expectation.

**Columns.** Bytes by `wc -c`; tokens = bytes / 4 (`BYTES_PER_TOKEN` in `scripts/gen_prompts.py`). Readers: who reads it and when (`auto` = Claude Code loads it; `grep` = read by requirement ID, never whole; `reads N` = tasks listing it). Pointer: what sends a reader there: C root `CLAUDE.md`, M `docs/ai-operating-manual.md`, D `docs/code-docs.md`, P `kit/prompts/TEMPLATE.md`, `-` none. Cited lines: lines other files cite as a backticked path and line number (outside `docs/decisions.md` and `docs/handoff/drafts/`, D-6770), with the last one in range; those keep number and text, and no line is added or removed before the last one (shorten in place there). "Old brand xN": the superseded name (D-3347) appears N times; the owner replaces it where it names the product and is not a quotation.

**Every compaction task** (D-6770, D-3891): names lines in plain text, never as a backticked path and line; its map names every crate `CLAUDE.md` it changes; each `(never N)` entry keeps its own line and tag; a merged line stays within 600 characters with one section tag and keeps its `(task NNN)` tags; its acceptance command uses `--base $(git merge-base origin/main HEAD)`; work over budget goes, largest savings first, to the map's `left` field (D-6769). Expected notes savings are an estimate: 40% of the task-note lines that share a requirement ID with a `rules` or `owns` line, plus 10% of the rest. "Shrinks by what the plan expects" means at least half of it, or `left` says why.

**Decision log.** The rows for `docs/decisions.md` and `docs/decisions-current.md` point to T720's `docs/reviews/decision-digest-plan.md` (areas, ranges, piece count, size target) and repeat none of it (D-4447).

## Root and crate guides and notes

| File | Bytes | Tokens | Readers | Pointer | Cited lines | Planned change (task) |
|---|---|---|---|---|---|---|
| `CLAUDE.md` | 6,633 | 1,658 | every session, auto | CMDP | 1, last line 5 | T514: names `docs/decisions-current.md` before the log; under 200 lines; T171 adds its section later |
| `adapters` guide | 4,543 | 1,135 | auto | DP | 7, last line 21 | T629, with its notes: only lines its notes repeat; cited lines keep number and text |
| `adapters` notes | 25,977 | 6,494 | grep | DP | 1, last line 26 | T629: one fact per entry; merge 34 task-note lines, 9,255 bytes sharing a requirement ID with a rules/owns line; expect about 5,374 bytes less (21%); budget 23 KB; nothing added or removed before line 26 (D-6772) |
| `ai` guide | 3,030 | 757 | auto | DP | 5, last line 22 | T629, with its notes: only lines its notes repeat; cited lines keep number and text |
| `ai` notes | 14,880 | 3,720 | grep | DP | 0 | T629: one fact per entry; merge 11 task-note lines, 3,136 bytes sharing a requirement ID with a rules/owns line; expect about 2,428 bytes less (16%); budget 14 KB |
| `businesses` guide | 6,982 | 1,745 | auto | DP | 3, last line 28 | T627, with its notes: only lines its notes repeat; cited lines keep number and text |
| `businesses` notes | 113,282 | 28,320 | grep | DP | 2, last line 222 | T627: one fact per entry; merge 189 task-note lines, 51,767 bytes sharing a requirement ID with a rules/owns line; expect about 26,858 bytes less (24%); budget 93 KB; 17 `(never N)` entries keep their own lines; nothing added or removed before line 222 (D-6762) |
| `calls` guide | 5,202 | 1,300 | auto | DP | 0 | T510, with its notes: only lines its notes repeat; cited lines keep number and text |
| `calls` notes | 46,965 | 11,741 | grep | DP | 0 | T510: one fact per entry; merge 68 task-note lines, 20,397 bytes sharing a requirement ID with a rules/owns line; expect about 10,815 bytes less (23%); budget 39 KB |
| `catalog` guide | 2,484 | 621 | auto | DP | 2, last line 11 | T629, with its notes: only lines its notes repeat; cited lines keep number and text |
| `catalog` notes | 12,990 | 3,247 | grep | DP | 0 | T629: one fact per entry; merge 20 task-note lines, 5,143 bytes sharing a requirement ID with a rules/owns line; expect about 2,841 bytes less (22%); budget 11 KB |
| `core` guide | 5,876 | 1,469 | auto | DP | 2, last line 28 | T629, with its notes: only lines its notes repeat; cited lines keep number and text |
| `core` notes | 32,956 | 8,239 | grep | DP | 1, last line 74 | T629: one fact per entry; merge 47 task-note lines, 6,550 bytes sharing a requirement ID with a rules/owns line; expect about 5,260 bytes less (16%); budget 30 KB; 2 `(never N)` entries keep their own lines |
| `intake` guide | 5,990 | 1,497 | auto | DP | 2, last line 27 | T508, with its notes: only lines its notes repeat; cited lines keep number and text |
| `intake` notes | 180,506 | 45,126 | grep | DP | 2, last line 534 | T508: one fact per entry; merge 254 task-note lines, 76,383 bytes sharing a requirement ID with a rules/owns line; expect about 40,965 bytes less (23%); budget 150 KB; 128 `(never N)` entries keep their own lines; nothing added or removed before line 33 (D-6762) |
| `jobs` guide | 3,931 | 982 | auto | DP | 2, last line 23 | T510, with its notes: only lines its notes repeat; cited lines keep number and text; a citation names line 44 of this 30-line file (stale, T499 ignores it) |
| `jobs` notes | 42,148 | 10,537 | grep | DP | 2, last line 108 | T510: one fact per entry; merge 69 task-note lines, 16,178 bytes sharing a requirement ID with a rules/owns line; expect about 9,068 bytes less (22%); budget 36 KB; line 108 pinned (D-6772) |
| `licensing` guide | 5,220 | 1,305 | auto | DP | 1, last line 13 | T510, with its notes: only lines its notes repeat; cited lines keep number and text |
| `licensing` notes | 48,057 | 12,014 | grep | DP | 0 | T510: one fact per entry; merge 84 task-note lines, 25,069 bytes sharing a requirement ID with a rules/owns line; expect about 12,326 bytes less (26%); budget 39 KB; 1 `(never N)` entries keep their own lines |
| `messaging` guide | 6,187 | 1,546 | auto | DP | 1, last line 7 | T509, with its notes: only lines its notes repeat; cited lines keep number and text |
| `messaging` notes | 101,465 | 25,366 | grep | DP | 0 | T509: one fact per entry; merge 143 task-note lines, 40,221 bytes sharing a requirement ID with a rules/owns line; expect about 22,212 bytes less (22%); budget 86 KB; 36 `(never N)` entries keep their own lines |
| `ops` guide | 3,035 | 758 | auto | DP | 4, last line 16 | T629, with its notes: only lines its notes repeat; cited lines keep number and text |
| `ops` notes | 23,237 | 5,809 | grep | DP | 1, last line 2 | T629: one fact per entry; merge 52 task-note lines, 6,503 bytes sharing a requirement ID with a rules/owns line; expect about 4,274 bytes less (18%); budget 21 KB |
| `payments` guide | 7,204 | 1,801 | auto | DP | 4, last line 17 | T507, with its notes: only lines its notes repeat; cited lines keep number and text |
| `payments` notes | 136,618 | 34,154 | grep | DP | 10, last line 410 | T507: one fact per entry; merge 179 task-note lines, 55,013 bytes sharing a requirement ID with a rules/owns line; expect about 30,165 bytes less (22%); budget 115 KB; 13 `(never N)` entries keep their own lines; nothing added or removed before line 227 (D-6762) |
| `picks` guide | 5,730 | 1,432 | auto | DP | 1, last line 29 | T627, with its notes: only lines its notes repeat; cited lines keep number and text |
| `picks` notes | 114,479 | 28,619 | grep | DP | 1, last line 84 | T627: one fact per entry; merge 169 task-note lines, 50,631 bytes sharing a requirement ID with a rules/owns line; expect about 26,637 bytes less (23%); budget 95 KB; 30 `(never N)` entries keep their own lines |
| `portals` guide | 5,094 | 1,273 | auto | DP | 1, last line 21 | T507, with its notes: only lines its notes repeat; cited lines keep number and text |
| `portals` notes | 165,013 | 41,253 | grep | DP | 4, last line 277 | T507: one fact per entry; merge 222 task-note lines, 63,992 bytes sharing a requirement ID with a rules/owns line; expect about 35,698 bytes less (22%); budget 139 KB; 58 `(never N)` entries keep their own lines |
| `privacy` guide | 7,460 | 1,865 | auto | DP | 0 | T510, with its notes: only lines its notes repeat; cited lines keep number and text; over 7,392 bytes: trim to at most 5,500 (D-5080, D-6772) |
| `privacy` notes | 53,932 | 13,483 | grep | DP | 0 | T510: one fact per entry; merge 73 task-note lines, 20,658 bytes sharing a requirement ID with a rules/owns line; expect about 11,590 bytes less (21%); budget 46 KB |
| `quotes` guide | 5,803 | 1,450 | auto | DP | 0 | T509, with its notes: only lines its notes repeat; cited lines keep number and text |
| `quotes` notes | 83,047 | 20,761 | grep | DP | 3, last line 261 | T509: one fact per entry; merge 137 task-note lines, 33,019 bytes sharing a requirement ID with a rules/owns line; expect about 18,210 bytes less (22%); budget 70 KB; 4 `(never N)` entries keep their own lines |
| `recovery` guide | 3,200 | 800 | auto | DP | 2, last line 10 | T629, with its notes: only lines its notes repeat; cited lines keep number and text |
| `recovery` notes | 10,196 | 2,549 | grep | DP | 0 | T629: one fact per entry; merge 14 task-note lines, 4,755 bytes sharing a requirement ID with a rules/owns line; expect about 2,446 bytes less (24%); budget 9 KB |
| `server` guide | 6,966 | 1,741 | auto | DP | 2, last line 32 | T628, with its notes: only lines its notes repeat; cited lines keep number and text; its `(never 25)` pointer stays |
| `server` notes | 136,919 | 34,229 | grep | DP | 2, last line 400 | T628: one fact per entry; merge 235 task-note lines, 31,921 bytes sharing a requirement ID with a rules/owns line; expect about 23,268 bytes less (17%); budget 123 KB; 65 `(never N)` entries keep their own lines |
| `site` guide | 2,934 | 733 | auto | DP | 0 | T629, with its notes: only lines its notes repeat; cited lines keep number and text |
| `site` notes | 30,281 | 7,570 | grep | DP | 1, last line 35 | T629: one fact per entry; merge 65 task-note lines, 9,691 bytes sharing a requirement ID with a rules/owns line; expect about 5,935 bytes less (20%); budget 27 KB |

## Documents under `docs/`

| File | Bytes | Tokens | Readers | Pointer | Cited lines | Planned change (task) |
|---|---|---|---|---|---|---|
| `docs/code-docs.md` | 8,944 | 2,236 | every task (reads), section 1 path; reads 833 | CMP | 4, last line 69 | T499: adds the writing standard (D-6770 items); line 3 still says the old brand (D-3347) |
| `docs/ai-operating-manual.md` | 18,145 | 4,536 | every non-worker session, start; reads 1 | C | 0 | T512: section 2 step 4 and step 6 become the state one-liners (D-4052), section 3 table cut, old brand in section 3; T514: digest pointer |
| `docs/owner-guide.md` | 8,799 | 2,199 | Casey, daily and weekly; reads 0 | - | 0 | T512: plain words kept, every section T123 names kept; no pointer sends a session here, so T514's budget is its only guard |
| `docs/build-notes.md` | 47,430 | 11,857 | grep by task or ID; reads 0 | DP | 0 | T512: notes a crate `NOTES.md` now holds become links; line 1 stays; old brand x0 |
| `docs/architecture.md` | 112,872 | 28,218 | most tasks (reads), sections 3 to 6 locked; reads 690 | CMDP | 23, last line 543 | T512: sections 7 to 12 only; nothing added or removed from section 7 to the last cited line (recompute at claim; 543 at GROK-PF6); 4 citations point past its end |
| `docs/test-design.md` | 514,460 | 128,615 | task prompts paste one entry; reads 32 | MDP | 58, last line 942 | T511: preambles only. Prose 22,797 bytes, 14,229 in uncited lines; the whole uncited prose is 2.8% of the file and the 1 to 2 KB Fable found cuttable is under 1% (5,144 bytes), so T511 hands in nothing (D-3891 item 5). Last cited line is 942 (a pf-2026-11-28 hand-off), not 938 |
| `docs/for-casey-review.md` | 697,528 | 174,382 | Casey; tasks append; reads 0 | CMP | 6, last line 3795 | T552: answered sections after the last line cited outside the log move byte-identical to `docs/archive/for-casey-review-phase1.md`; last `## ` section stays. T552 at base db01f8e: the last line cited outside the log is `:3795` (`kit/prompts/T237.md:100`, `kit/prompts/T578.md:9`, `kit/tasks.json:41539`), inside the second-to-last section "Texting registration plan" (from `:3769`), so nothing was movable and the file stays whole until a later plan change unpins those citations (D-7233) |
| `docs/decisions.md` | 6,630,844 | 1,657,711 | grep by D-number; reads 0 | CMDP | 294, last line 3188 | digest pieces T500 to T506, T553 to T558: see `docs/reviews/decision-digest-plan.md` (T720); append-only |
| `docs/decisions-current.md` | 193,721 | 48,430 | none yet; T514 points sessions here; reads 0 | - | 0 | T720's plan (`docs/reviews/decision-digest-plan.md`); T626 brings it current after the war games |
| `docs/governance.md` | 21,992 | 5,498 | every session, start (sections 1, 2); reads 12 | CMP | 4, last line 53 | none: locked blueprint, plan change only |
| `docs/sources.md` | 5,808 | 1,452 | every session, start; reads 1 | CM | 26, last line 53 | none: locked blueprint, plan change only |
| `docs/constitution.md` | 41,168 | 10,292 | every session, start; reads 1 | CMP | 1, last line 131 | none: locked blueprint, product rules |
| `docs/brains/README.md` | 4,585 | 1,146 | reads 0 | M | 0 | T513: repeated advice said once, rule tags and checklist heading kept; uncited, may reorganize; old brand x2; fix the sentence calling brains locked (D-6765) |
| `docs/brains/accessibility-forms.md` | 28,894 | 7,223 | reads 82 | - | 11, last line 156 | T513: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 156; old brand x15 |
| `docs/brains/ai-intake.md` | 31,873 | 7,968 | reads 23 | - | 13, last line 174 | T513: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 174; old brand x5 |
| `docs/brains/contractor-lead-experience.md` | 24,572 | 6,143 | reads 33 | - | 5, last line 136 | T513: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 136; old brand x20 |
| `docs/brains/deploy-operations.md` | 37,710 | 9,427 | reads 18 | - | 13, last line 150 | T513: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 150; old brand x3 |
| `docs/brains/email-deliverability.md` | 22,952 | 5,738 | reads 50 | - | 10, last line 118 | T513: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 118; old brand x13 |
| `docs/brains/legal-terms-privacy.md` | 38,846 | 9,711 | reads 14 | - | 16, last line 169 | T551: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 169; old brand x27 |
| `docs/brains/operator.md` | 19,094 | 4,773 | reads 0 | - | 0 | T551: repeated advice said once, rule tags and checklist heading kept; uncited, may reorganize; old brand x10 |
| `docs/brains/payments-stripe.md` | 26,083 | 6,520 | reads 117 | - | 9, last line 160 | T551: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 160; old brand x11 |
| `docs/brains/postgres-operations.md` | 20,563 | 5,140 | reads 128 | - | 11, last line 66 | T551: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 66; old brand x1 |
| `docs/brains/rust-production.md` | 28,387 | 7,096 | reads 444 | - | 0 | T551: repeated advice said once, rule tags and checklist heading kept; uncited, may reorganize; old brand x3 |
| `docs/brains/sms-compliance.md` | 31,527 | 7,881 | reads 120 | - | 7, last line 142 | T551: repeated advice said once, rule tags and checklist heading kept; nothing added or removed before line 142; old brand x22 |

Grouped rows (D-7071): files no task of the pass changes.

| Folder | Files | Bytes | Tokens | Cited lines | Planned change |
|---|---|---|---|---|---|
| `docs/` | 13 | 250,546 | 62,631 | 50 | none: no task of the pass owns them; reference files read by grep when a prompt lists them, locked ones (threat model) change only by plan change |
| `docs/architecture/` | 23 | 277,817 | 69,446 | 3 | none: T512 reads the parts but changes only the index notes in `docs/architecture.md` (D-6761) |
| `docs/audit/` | 9 | 126,527 | 31,629 | 15 | none: dated audit records, kept as evidence; cited lines pinned |
| `docs/audits/` | 4 | 105,065 | 26,264 | 0 | none: phase-1 audit records (T125, T126, T549, T550), kept as evidence; T140 and T171 add their own files |
| `docs/reviews/` | 18 | 196,182 | 49,040 | 7 | none: dated review records and inputs; this plan and the digest plan are task-owned (T498, T720) |
| `docs/compliance/` | 9 | 64,609 | 16,149 | 1 | none: ISMS records Casey signs; changed by their own tasks |
| `docs/copy/` | 4 | 21,049 | 5,261 | 9 | none: customer-copy sources, changed only with the copy they feed |
| `docs/legal/` | 12 | 83,924 | 20,977 | 24 | none: legal text, changed only by a legal task and Casey |
| `docs/pilot/` | 5 | 199,184 | 10,636 | 0 | none: pilot run sheets for Casey (tracker is a binary spreadsheet) |
| `docs/design/` | 1 | 35,894 | 8,973 | 37 | none: the design spec (assets excluded); changed only by plan change |

## `docs/handoff/` (three rows, D-7071)

| Set | Files | Bytes | Tokens | Cited lines | Planned change |
|---|---|---|---|---|---|
| dated `20*.md` | 116 | 951,895 | 237,930 | 11 | T514 archives by its own rule (newest four and cited ones stay) |
| `drafts/` | 909 | 15,316,700 | 3,828,830 | 64 | none: audit drafts, T499's scan skips them (D-6770) |
| undated files and `pf-*` folders | 57 | 1,375,886 | 343,949 | 0 | none: `HANDOFF.md`, plans and review records stay (T514 rule) |

## What a cold session would miss

- `docs/decisions-current.md` (the digest) is named by no pointer; T514 adds it to the root `CLAUDE.md`, the manual and the prompt template.
- `docs/README.md`, step 2 of `docs/code-docs.md` section 1, does not exist until T141.
- `docs/owner-guide.md` has no pointer from any of C, M, D or P; Casey reaches it from the hand-over (T141).
- The manual's start routine reads all of `kit/state.json` (about 1.8 MB); T512 replaces it with the one-liners (D-4052).
- Some citations point past their file's end (`docs/architecture.md`, the jobs guide); they pin nothing and T499 ignores them.

## Cold-start baseline (T171)

A fresh session reading the root `CLAUDE.md` list as written (itself; `BUILD_BRIEF.md` sections 2 and 7; `docs/constitution.md`; the changes file; `docs/sources.md`; `docs/governance.md`; `docs/ai-operating-manual.md`) spends about **36,636 tokens** before any task file. Following `docs/code-docs.md` section 1 for a change (plus `docs/code-docs.md`, `docs/architecture.md` whole and a median crate guide; `docs/README.md` does not exist until T141; spec lines and grep hits not counted) brings it to about **68,395 tokens** before the first edit. T171 compares its drill with these two numbers.

## Size budgets (T514)

T514 writes `kit/doc_budgets.json` at about 10% over each size at claim, after every dep; these are the proposed limits from today's sizes and the expected changes.

| Path | Now | Proposed limit | Kind |
|---|---|---|---|
| `CLAUDE.md` | 6,633 | 9,216 (T141, T171 add a section; 200 lines stays) | fails |
| `docs/code-docs.md` | 8,944 | 11,264 (T499's standard) | fails |
| `docs/ai-operating-manual.md` | 18,145 | 18,432 (T512 cut, T514 pointer) | fails |
| `docs/owner-guide.md` | 8,799 | 11,264 (room for T141, D-6772) | fails |
| `docs/README.md` | none yet | target 12,288 (one line per folder and document plus common changes, T141) | fails |
| app crate `CLAUDE.md` | at most 8,192 | the existing cap (`check_code_docs.py`) | reports |
| `app/*/NOTES.md` | 1,372,948 in all | per crate, the notes rows' budget (about 1,076,578 in all after the pass) | reports |
| `docs/decisions-current.md` | 193,721 | 204,800 (T720) | reports |
| `docs/architecture.md` | 112,872 | 112,640 | reports |
| `docs/test-design.md` | 514,460 | 566,272 (T511 changes nothing) | reports |
| `docs/build-notes.md` | 47,430 | 45,056 | reports |
| `docs/for-casey-review.md` | 697,528 | 110% of its size after T552 | reports |

