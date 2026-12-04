# PLAN-D21-FINAL checks

## Verdict: HOLD — one validator ownership conflict

Snapshot: supplied eae37c2, static only. All seven requested defect fixes are represented. The six new task IDs and exact ruled dependency lists are retained; no new barrier type, no test edits. The actual validator reports one error because `app/` is a prefix that includes `app/server/tests/sentinel.rs`, even when T971’s prose excludes server. The overlap test in `scripts/validate_tasks.py:634–638` and ownership check at 659–674 do not support negative path ownership. **Do not apply/claim as validator-green.**

**Minimal proposed correction (not included in the deliverable):** add T966 to T971’s dependencies (65 total, the original 64 frontier entries plus T966). This makes the two owners ordered, leaves T966 free to run beside the build, leaves T972’s dependencies unchanged, and introduces no cycle. A separate static validation of precisely this extra edge returned zero errors. Fable/overseer must authorize the extra edge because the table says T971 owns the 64-task frontier as proposed. No validator or ownership policy was weakened.

## Per-task checks

| Task | Owns count | Budget files | Budget lines | Goal chars | New direct dependencies |
|---|---:|---:|---:|---:|---|
| T120 | 1 | 1 | 600 | 2740 | T966, T967, T968, T969 |
| T549 | 1 | 1 | 600 | 2435 | T972 |
| T550 | 1 | 1 | 600 | 2474 | T972 |
| T125 | 1 | 1 | 600 | 2721 | None |
| T126 | 2 | 2 | 800 | 2417 | T558, T705, T788, T852, T853, T885, T897, T908, T909, T921, T972 |
| T966 | 3 | 3 | 400 | 868 | T217, T849 |
| T967 | 8 | 8 | 600 | 1251 | T118, T119, T222, T850, T851, T941 |
| T968 | 1 | 1 | 600 | 1821 | T853, T967 |
| T969 | 2 | 2 | 600 | 2000 | T118, T119, T967 |
| T971 | 3 | 14 | 800 | 2061 | T122, T123, T217, T309, T496, T518, T522, T532, T533, T548, T558, T563, T590, T602, T612, T616, T618, T623, T660, T661, T682, T686, T688, T690, T705, T739, T743, T749, T777, T778, T780, T781, T788, T790, T805, T822, T823, T826, T852, T853, T867, T868, T870, T876, T885, T891, T895, T896, T897, T901, T906, T907, T908, T909, T919, T921, T927, T930, T931, T933, T936, T937, T938, T954 |
| T972 | 3 | 14 | 800 | 2040 | T971, T966 |

Original stage-5 pre-audit set: 439 tasks (excluding sentinel, audit parts and T126). Missing from T971 closure: none. Missing from T549/T550/T125/T126 closures respectively: T549: none; T550: none; T125: none; T126: none.

## Implementation and schema notes

- The brief explicitly requests a `budget` object containing files/lines; the earlier input uses `budget_lines`. Final edits use the explicit brief schema (`budget` partial update preserving context_pct). T126 retains its original 800-line allowance as a cleanup task; the validator requires two budget files for its two remaining explicit owned files. Shared documentation edits follow the claim-base shared-path rules. New context percentages are the input planning estimates, not measured regenerated prompt sizes.
- T120/T968/T969 rely on the unchanged journey closing checks rather than duplicating the ledger. T967 may add only fixture/capture seams while preserving default behavior and original assertions. Final sentinel evidence must be refreshed after cleanup if code differs from the earlier claim base; no new dependency for the sentinel was added.
- Audit goals as well as acceptance additions clarify the ASVS stage-5/T140 distinction and move the D-5567 late-dependency instruction to T971. The exact `old` goal strings are preserved as replacement keys; historical line citations within those keys are not new task citations.
- T126 keeps architecture/build notes, original Twin proof command (in unchanged acceptance), and row-5 evidence. At this snapshot `docs/architecture/` is not in shared_paths; D-6022 directs index notes until authorized shared ownership exists. Do not edit unowned split parts. Migrations are append-only.
- Applied exact JSON edits to a separate repository copy, appended D-6334, ran the unmodified validator; then tested the extra edge separately and restored the exact ruled graph. No generated prompts/lock regeneration, live state access, Rust builds, CI, Twin, Ally, or product tests. No tagged ASVS retrieval. This is plan validation only; actual cleanup size and runtime proof remain unmeasured.

## Actual validator output: exact ruled graph

`python scripts/validate_tasks.py` — exit 1

```text
ERROR T966 and T971 can run in either order but both own app/server/tests/sentinel.rs / app/
Tasks: 900
By type: audit 7, build 561, cleanup 9, docs 35, gate 8, harness 280
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 450, 6 89, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 796, claude-sonnet-5-5 96
Opus reviewer: 887
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 1
```

## Separate diagnostic: add T966 to T971 deps (not applied to deliverables)

`python scripts/validate_tasks.py` — exit 0

```text
Tasks: 900
By type: audit 7, build 561, cleanup 9, docs 35, gate 8, harness 280
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 450, 6 89, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 796, claude-sonnet-5-5 96
Opus reviewer: 887
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0
```
