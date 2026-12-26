# PLAN-D21 checks

Snapshot: supplied main eae37c2; static only. New ID placeholders T966–T974; no live state. The existing Phase 1 stage-5 pre-audit set has 439 tasks; direct frontier: T122, T123, T309, T496, T518, T522, T532, T533, T548, T558, T563, T590, T602, T612, T616, T618, T623, T660, T661, T682, T686, T688, T690, T705, T739, T743, T749, T777, T778, T780, T781, T788, T790, T805, T822, T823, T826, T852, T853, T867, T868, T870, T876, T885, T891, T895, T896, T897, T901, T906, T907, T908, T909, T919, T921, T927, T930, T931, T933, T936, T937, T938, T954. All stage-5 tasks in this set are deliberately included (conservative superset of audited code, harness, guides and tests); stage-6 post-proof tasks excluded.

| Task | Owned paths | Changed-file cap | Line cap | Goal chars | New direct deps (or all for new task) |
|---|---:|---:|---:|---:|---|
| T120 | 1 | 1 | 600 | 2797 | T966, T967, T968, T969, T970 |
| T549 | 1 | 1 | 600 | 2269 | T558, T602, T616, T618, T660, T661, T682, T686, T690, T705, T739, T743, T777, T780, T781, T788, T790, T805, T852, T853, T885, T891, T895, T896, T897, T901, T906, T908, T909, T919, T921, T927, T930, T931, T933, T936, T937, T938, T954, T974 |
| T550 | 1 | 1 | 600 | 2308 | T558, T602, T616, T618, T660, T661, T682, T686, T690, T705, T739, T743, T777, T780, T781, T788, T790, T805, T852, T853, T885, T891, T895, T896, T897, T901, T906, T908, T909, T919, T921, T927, T930, T931, T933, T936, T937, T938, T954, T974 |
| T125 | 1 | 1 | 600 | 2590 | T120, T974 |
| T126 | 1 | 1 | 600 | 1764 | T558, T705, T788, T852, T853, T885, T897, T908, T909, T921, T974 |
| T971 | 10 | 10 | 600 | 1569 | T122, T123, T217, T309, T496, T518, T522, T532, T533, T548, T558, T563, T590, T602, T612, T616, T618, T623, T660, T661, T682, T686, T688, T690, T705, T739, T743, T749, T777, T778, T780, T781, T788, T790, T805, T822, T823, T826, T852, T853, T867, T868, T870, T876, T885, T891, T895, T896, T897, T901, T906, T907, T908, T909, T919, T921, T927, T930, T931, T933, T936, T937, T938, T954 |
| T972 | 10 | 10 | 600 | 1886 | T122, T123, T309, T496, T518, T522, T532, T533, T548, T558, T563, T590, T602, T612, T616, T618, T623, T660, T661, T682, T686, T688, T690, T705, T739, T743, T749, T777, T778, T780, T781, T788, T790, T805, T822, T823, T826, T852, T853, T867, T868, T870, T876, T885, T891, T895, T896, T897, T901, T906, T907, T908, T909, T919, T921, T927, T930, T931, T933, T936, T937, T938, T954, T971 |
| T973 | 5 | 10 | 600 | 1769 | T122, T123, T309, T496, T518, T522, T532, T533, T548, T558, T563, T590, T602, T612, T616, T618, T623, T660, T661, T682, T686, T688, T690, T705, T739, T743, T749, T777, T778, T780, T781, T788, T790, T805, T822, T823, T826, T852, T853, T867, T868, T870, T876, T885, T891, T895, T896, T897, T901, T906, T907, T908, T909, T919, T921, T927, T930, T931, T933, T936, T937, T938, T954, T972 |
| T974 | 9 | 10 | 600 | 777 | T885, T909, T973 |
| T966 | 3 | 3 | 400 | 874 | T217, T974 |
| T967 | 8 | 8 | 600 | 1276 | T119, T222, T850, T851, T941, T966 |
| T968 | 1 | 1 | 600 | 1946 | T853, T967 |
| T969 | 1 | 1 | 600 | 1923 | T118, T967 |
| T970 | 1 | 1 | 600 | 1921 | T119, T967 |

**T120: newly required stage-5 ancestors (183):** T111, T112, T113, T114, T116, T117, T122, T123, T158, T206, T210, T218, T222, T229, T305, T309, T373, T410, T434, T478, T496, T500, T501, T502, T503, T504, T505, T506, T518, T522, T524, T525, T528, T531, T532, T533, T544, T548, T553, T554, T555, T556, T557, T558, T563, T587, T590, T602, T605, T612, T616, T618, T619, T621, T622, T623, T624, T648, T652, T655, T657, T660, T661, T666, T668, T670, T682, T686, T688, T690, T700, T705, T720, T727, T732, T733, T734, T736, T737, T739, T743, T744, T746, T749, T750, T751, T752, T753, T760, T762, T765, T773, T777, T778, T779, T780, T781, T782, T786, T787, T788, T790, T800, T802, T805, T811, T815, T822, T823, T826, T830, T834, T835, T836, T837, T843, T846, T850, T851, T852, T853, T863, T867, T868, T869, T870, T871, T876, T879, T880, T881, T882, T883, T884, T885, T886, T887, T888, T889, T891, T894, T895, T896, T897, T899, T901, T902, T903, T904, T906, T907, T908, T909, T910, T912, T913, T914, T915, T916, T918, T919, T921, T925, T927, T928, T929, T930, T931, T932, T933, T936, T937, T938, T954, T966, T967, T968, T969, T970, T971, T972, T973, T974.

**T549: newly required stage-5 ancestors (91):** T500, T501, T502, T503, T504, T505, T506, T553, T554, T555, T556, T557, T558, T602, T616, T618, T652, T655, T660, T661, T670, T682, T686, T690, T705, T720, T739, T743, T752, T773, T777, T780, T781, T786, T787, T788, T790, T805, T834, T835, T836, T837, T843, T852, T853, T881, T882, T883, T884, T885, T886, T887, T888, T889, T891, T894, T895, T896, T897, T899, T901, T902, T903, T904, T906, T908, T909, T910, T913, T914, T919, T921, T925, T927, T930, T931, T932, T933, T936, T937, T938, T954, T966, T967, T968, T969, T970, T971, T972, T973, T974.

**T550: newly required stage-5 ancestors (91):** T500, T501, T502, T503, T504, T505, T506, T553, T554, T555, T556, T557, T558, T602, T616, T618, T652, T655, T660, T661, T670, T682, T686, T690, T705, T720, T739, T743, T752, T773, T777, T780, T781, T786, T787, T788, T790, T805, T834, T835, T836, T837, T843, T852, T853, T881, T882, T883, T884, T885, T886, T887, T888, T889, T891, T894, T895, T896, T897, T899, T901, T902, T903, T904, T906, T908, T909, T910, T913, T914, T919, T921, T925, T927, T930, T931, T932, T933, T936, T937, T938, T954, T966, T967, T968, T969, T970, T971, T972, T973, T974.

**T125: newly required stage-5 ancestors (91):** T500, T501, T502, T503, T504, T505, T506, T553, T554, T555, T556, T557, T558, T602, T616, T618, T652, T655, T660, T661, T670, T682, T686, T690, T705, T720, T739, T743, T752, T773, T777, T780, T781, T786, T787, T788, T790, T805, T834, T835, T836, T837, T843, T852, T853, T881, T882, T883, T884, T885, T886, T887, T888, T889, T891, T894, T895, T896, T897, T899, T901, T902, T903, T904, T906, T908, T909, T910, T913, T914, T919, T921, T925, T927, T930, T931, T932, T933, T936, T937, T938, T954, T966, T967, T968, T969, T970, T971, T972, T973, T974.

**T126: newly required stage-5 ancestors (33):** T500, T501, T502, T503, T504, T505, T506, T553, T554, T555, T556, T557, T558, T705, T786, T787, T788, T852, T853, T885, T897, T908, T909, T921, T966, T967, T968, T969, T970, T971, T972, T973, T974.

All modified tasks are within explicit limits; changed-file caps for existing edited owns lists recomputed from owns (the edit schema has no budget_files key). New harness directory sweeps have cap 10, never blanket permission to edit tests. Context percentages for new tasks are planning estimates; regenerate prompts/context/lock at application. Existing original T126 800-line/14-file allowance is replaced with 600/1.

Validator run uses temporary numeric decision D-999999 in the extracted copy only because validate_tasks.py requires a real numeric known decision; deliverables retain D-XXXX. No source implementation, Rust, E2E, CI, Twin, ASVS retrieval or live task state inspected.

## Actual validator output

Command: `python scripts/validate_tasks.py` (exit 0)

```text
Tasks: 903
By type: audit 7, build 561, cleanup 9, docs 35, gate 8, harness 283
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 453, 6 89, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 799, claude-sonnet-5-5 96
Opus reviewer: 890
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0

```

Static duplicate scan on original source snapshot: `python scripts/check_duplicates.py --strict` printed 24 groups, 4 kept, 20 findings. It is a cleanup input, not a passing result. Actual change volume is unmeasured; the proposed shard ceilings are hard stops, not predictions. No existing source or tests changed. A new task may be necessary if a real shard exceeds its ceiling or cross-shard ownership needs a separate precise fix. The generated prompts and lock were not regenerated; overseer must regenerate on application and validate with its assigned decision ID.
