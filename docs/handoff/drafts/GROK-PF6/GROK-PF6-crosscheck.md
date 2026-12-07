# GROK-PF6 crosscheck: issues that span several tasks

Same snapshot and rules as `GROK-PF6.md`. "Computed" means a script over `kit/tasks.json` (946 tasks, transitive deps). Absent files are listed once in `GROK-PF6.md`.

## 1. The reconcile command and the ledger source (T235, T237, T238, T239)
- T235's acceptance and all three round acceptances run `python3 -m wargames reconcile`, for example `kit/prompts/T239.md:11` "is green over every job of the campaign so far". That command needs a `reconcile` route in T234's `wargames/__main__.py`, and T234's plan has only `run` (`kit/tasks.json:37854`).
- T235 is blocked (GROK-PF6 T235 Gap 2). T237 to T239 own `wargames/` and are not, but their text should match whatever T235 adopts.
- The ledger side doesn't exist: no owner ledger export (T235 Gap 1). The business statement covers only the current month (`app/server/src/business_portal.rs:672` "this month's statement as a CSV download"). So a campaign that crosses a month boundary can't re-read earlier statements under fix (a) unless each month is read inside that month.
- **One plan edit:** in all four acceptances, use `python3 -m wargames.reconcile`, and define the ledger source once in T235's goal (fix a or b). T237 to T239 then inherit it.

## 2. Test ownership and copy in the three war-game rounds (T237, T238, T239)
All three have the same owns list (`wargames/`, `app/`, `migrations/`, three Rust/e2e test folders and the report) and the same three gaps:
- No `tests/wargames/`. The Python harness tests belong to T234, T235 and T297 (`kit/tasks.json:37815` "tests/wargames/test_wargames.py"). A harness finding has nowhere owned for its regression test.
- `kit/prompts/T237.md:135` "This task owns no test file." (line 124 in T238 and T239).
- A customer-copy stop that contradicts owning `app/` (`kit/prompts/T237.md:163`).

**One plan edit:** add `tests/wargames/` to all three, fix the Run-your-tests sentence, and add the customer-copy routing clause. They are ordered T237, then T238, then T239, so there is no clash.

## 3. Per-conversation AI counts (T237, T238, T239)
All three read like `kit/prompts/T237.md:11` "AI calls made per abusive conversation … (from the `ai.call_stat` counts on the owner pages)". The owner figures are totals only: `app/ai/src/health_figures.rs:6` "Counts only, never a subject or a". **One wording fix** across all three: local-lane counts grouped by `subject_id`, and window totals from an abuser-only run on the test site.

## 4. The D-3891 freeze and the architecture part files (T512, T142)
- The last cited line in `docs/architecture.md` is now 543 (`kit/tasks.json:17893`), so no line in sections 7 to 12 (303 to 371) may be added or removed. T512 has the freeze sentence but cites the stale `:397`. T142 lacks it.
- Sections 7 to 12 now sit mostly in `docs/architecture/07-adapters.md` to `12-keeping-this-file-true.md`, `harness-runner.md` and `harness-checks.md`, which are reads only for both tasks. T885's follow-up plan change, which makes them common paths (`kit/tasks.json:61408`), hasn't landed.
- Both tasks should get the same sentence: *sections 7 to 12 means the interim index notes until the parts are common paths*.
- Stale pins outside scope: `docs/architecture.md:543` "| POST | /b/team/role | portals | yes |" is pinned by T106, which meant the `/healthz` row. T305's `:706` to `:708` lie past the end of the 555-line file. The rule pins them anyway, so don't read the pin list as correct anchors.

## 5. T499's record holds two rule texts
`kit/tasks.json:34643` still says "Across the whole tree, any backticked `path:N`" and then adds D-6751: "citations of files the map does not name are not checked". The second governs. Fix: delete the first sentence from T499's goal (T499 is outside the 18; its prompt is absent). Consequence for T507 and T508: a crate `CLAUDE.md` that is changed but not named in the map escapes both the lossless check and its pins (T507 and T508 Gap 2).

The checker also can't see the `cites` arrays (14 lines of `docs/test-design.md`), plain-text citations or bare `:N` continuations. Every such citing task is an ancestor of the compaction task that touches the file, so nothing is live today.

## 6. Suggested deps (all computed cycle-free)

| Add | To | Why |
|---|---|---|
| T992 | T136 | J1 to J4 must run after the web-chat and owner fixes for T142 to certify stage 6 |
| T761 | T142 | the last stage-6 task outside T142's closure (T143 already waits on it) |
| T538 | T126 | the only stage-5 task outside T126's closure; harmless if done |
| T132 | T507 | T132 rewords pinned `app/payments/NOTES.md:227`; `docs/code-docs.md:24` bars condensing while a crate's writer is in flight |
| T659 | T508 | T659 makes pinned `app/businesses/NOTES.md:222` false |

More broadly, T507 is unordered with 32 tasks that own payments or portals files, and T508 with 31 in businesses, intake or picks (computed). Whether the runner keeps them apart is can't tell (`runner/` absent).

## 7. `docs/for-casey-review.md` writers without order (T242, T552)
T242 appends a section through the common path. T552 moves answered sections out byte-identical under a map with a base SHA. Neither is in the other's closure (computed). If T242 merges after T552's base, T552's check sees a changed source. Fix: add T552 to T242's deps, or tell T552 to rebase its map onto the latest main before hand-in.

## 8. `kit/doc_budgets.json` and T171's headroom (can't tell)
Only T514 and T142 own `kit/doc_budgets.json` (computed). T171 runs between them (T514 is its ancestor, T142 its descendant). T171 must add a section to root `CLAUDE.md` and fix `docs/README.md`, both held to limits about 10% over post-compaction size. Both files and the budgets file are absent, so the headroom can't be measured. If it is too small, T171 stops. Cheap guard: T171 also owns `kit/doc_budgets.json`, solely to raise those two entries with a reason.

## 9. The phase-2 documentation pass rests on T142 alone
T507 to T513 each pass their overflow to T142 (`kit/prompts/T512.md:9` "list the rest in the map's `left` field for T142"). T514 passes it the digest backlog. Phase 2 adds crate-notes growth from T975 to T992 and the war-game fixes. All of it lands on one task with 6 files and 400 lines (T142 Gap 1). Phase 1 used 13 digest pieces and 4 notes tasks. The digest size after D-4447 is can't tell (`docs/decisions.md` absent). If it is above about 300 KB, it is a second T142 blocker.

## 10. Missing acceptance lines
T141, T142, T171 and T140 each say it, as `kit/prompts/T141.md:177` "done means its acceptance line holds", yet their records have no acceptance (T142: `null`). T159 also has none, but its prompt names a test entry, so it was left CLEAR. One plan pass can add the four lines given in GROK-PF6.


## Decisions for Casey
1. **T235 ledger source:** (a) the statement CSVs plus money-view totals, read inside each month, or (b) a new owner ledger-entry CSV task before T235.
2. **Reconcile entry point:** use `python3 -m wargames.reconcile` in T235, T237, T238 and T239, or let T235 own `wargames/__main__.py`.
3. **T142 budget:** (a) add phase-2 notes and digest tasks before T142, or (b) raise T142 to 26 files and 1,600 lines.
4. **T512 and T142 scope:** accept interim index notes only now, or wait for T885's plan change and name the parts.
5. **War-game rounds:** one plan edit adding `tests/wargames/`, the copy-routing clause and the AI-count wording to T237, T238 and T239.
6. **Deps:** approve the five additions in section 6, plus T552 before T242.
7. **T171 headroom:** let T171 raise its two `kit/doc_budgets.json` entries, or accept the risk.
