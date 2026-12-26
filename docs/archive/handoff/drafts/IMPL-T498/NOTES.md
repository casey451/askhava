# T498 ahead-of-time draft: notes

Base: origin/main 1d0cd61a (Dec 10, 2026). T498 is still QUEUED behind T126/T125/T127, so the worker must re-measure on its claim's main.

## Files
- `doc-efficiency-plan.md`: the drafted `docs/reviews/doc-efficiency-plan.md` (19,789 bytes; cap 24,576).
- `T498.patch.txt`: `git diff origin/main` with the new file added via `git add -N` (1 file, +136 lines).
- `measure.py`: measures and writes the whole plan file (standard library only; about 1 s).

## Re-measure on the claim branch
    cd <repo root on claim branch>
    python3 /tmp/claude-0/t498-draft/measure.py            # writes docs/reviews/doc-efficiency-plan.md
    python3 /tmp/claude-0/t498-draft/measure.py --json /tmp/raw.json   # also dump per-file numbers
    wc -c docs/reviews/doc-efficiency-plan.md               # must be <= 24576
    grep -nE '`[^` ]*:[0-9]+' docs/reviews/doc-efficiency-plan.md     # must print nothing (D-6770)
The planned-change texts are in `OWN`, `EXTRA`, `REST_REASON`, `NOTE_TXT`, `GUIDE_TXT` in measure.py. If a new crate or docs folder appears, the script prints a `PLAN GAP: no task` row or leaves it out of the grouped rows: check `git ls-files docs | cut -d/ -f2 | sort -u` against `REST_REASON`.

## How each number is made
- Tokens = bytes // 4 (`scripts/gen_prompts.py` BYTES_PER_TOKEN).
- Cited lines: backticked `path:N`, `path:N-M` and bare `:N` within 12 characters after one, in every tracked text file except docs/decisions.md, docs/handoff/drafts/ and the plan itself; lines past a file's end are counted as stale, not as pins.
- Notes saving estimate: 40% of `(task NNN)` lines whose requirement IDs meet a `rules`/`owns` line, plus 10% of the rest; budget = 110% of the result, rounded up to 1 KB.
- test-design prose: lines that are not TD rows, table headers or section-5 journey steps; "free" = in uncited lines.
- Cold start: root CLAUDE.md + BUILD_BRIEF.md sections 2 and 7 + constitution + changes file + sources.md + governance.md + manual (36,636 tokens); plus code-docs.md, architecture.md whole and the median crate guide (68,316 tokens).

## Checks run (worktree at 1d0cd61a, plan file added)
- `wc -c` plan: 19,789 bytes (<= 24 KB).  No backticked `path:N` in the plan.
- `python3 scripts/check_code_docs.py`: 0 problems.
- `python3 scripts/pii_scan.py --root .`: 0 findings.
- `python3 -m pytest tests/docs -q`: 3193 passed, 8 skipped.
- `python3 scripts/check_plan_lock.py`: 86 items match.
- Not run: `bash scripts/smoke.sh`, `scripts/prehandin.sh` (worker runs them).

## Gaps and things the worker must check
1. PLAN GAP candidate: T171 must compare with this plan's baseline but does not list it in `reads` (`kit/tasks.json:42309-42311` lists only docs/code-docs.md and docs/architecture.md). Smallest change: add `docs/reviews/doc-efficiency-plan.md` to T171's reads. Not T498's to fix; put in the report.
2. D-7071 names three handoff rows (dated, drafts/, undated files) but `docs/handoff/pf-2026-11-26/`, `pf-2026-11-27/`, `pf-2026-11-28/` exist; the draft folds them into the undated row. They also pin lines: `docs/handoff/pf-2026-11-28/PF-ES-WEB_opus_verification.md:26` cites test-design lines 941-942, so test-design's last cited line is 942, not the 938 T511's goal names (T499's scan skips only drafts/).
3. test-design "under 1%" verdict rests on 14,229 bytes of uncited prose (2.8% of the file); 1% is 5,144 bytes, so a saving under 1% needs the in-place cut below 36% of all uncited prose. The worker should skim sections 1 to 4 and 6 by line range to confirm before keeping "T511 hands in nothing".
4. `app/privacy/CLAUDE.md` is 7,460 bytes, over D-5080's 7,392 trigger: T510 trims (D-6772 already says so).
5. Old brand name ("Ask Hava"/"Havasu Home Quotes") remains in docs/code-docs.md line 3, manual section 3, build-notes (13), architecture.md (2), test-design (2), every brain, ops and recovery guides. The plan flags counts; no pass task is told to rename them explicitly.
6. `docs/for-casey-review.md` last cited line is now 3795 (T552's goal says 2214 on Nov 16); T552 recomputes at claim.
7. "Owner guide" has no pointer from C/M/D/P.
8. The pass rows for crate guides say "only lines its notes repeat"; the worker should confirm against `docs/code-docs.md` section 2 (condense only while no task writes the crate, D-6771).
