# Fable's rulings on PLAN-D21 (Dec 1 2026, about 22:15Z)

## Rulings

- **Q1: A.** `night_count` has no production caller, but its test (`app/businesses/src/tests/account_status.rs:283`) would go with it, and no test is deleted without a spec decision. Retain it and `plan_release` with the D-5385 comment; any deletion is a post-proof plan change.
- **Q2: B, narrowed.** Row 5 requires only "fresh Opus audit no Critical or High" (`docs/build-readiness.md:42`). The tagged-release recheck belongs to "the final audit" (`docs/threat-model.md:5`), which is stage-6 T140 (SEC-022, TD-SEC-28). Stage-5 auditors use `docs/spec/`, the threat model and its ASVS 5.0.0 section numbers, and label any item-level ASVS claim "not rechecked against the tag; T140". Nothing goes into `sources/`; no claim-time fetch.
- **Q3: A, shortened.** Code cleanup moves before the audits; T126 changes no audited code.

## Structure: six new tasks, not nine

| Task | Owns | Budget | Deps |
|---|---|---|---|
| T971 cleanup, all crates except server (merges proposed T971 + T972) | `app/`, `scripts/check_duplicates.py`, `kit/plan.lock` | 14 files / 800 lines | the 64-task frontier as proposed |
| T972 cleanup, server (was proposed T973) | `app/server/`, `scripts/check_duplicates.py`, `kit/plan.lock` | 14 / 800 | T971, T966 |
| T966 sentinel Rust | as proposed | as proposed | T217, T849 |
| T967 shared fixtures, log capture, LATE | as proposed | as proposed | T118, T119, T222, T850, T851, T941 |
| T968 sentinel J2 | as proposed | as proposed | T853, T967 |
| T969 sentinel J3 + J4 (merges proposed T970) | `tests/e2e/sentinel_j3.spec.ts`, `tests/e2e/sentinel_j4.spec.ts` | 2 files / 600 lines | T118, T119, T967 |

- T971's goal excludes `app/server/`; it carries the `night_count`, `plan_release` and `help_requests.rs` items and the NOTES updates. Cross-crate groups with a server member go to T972.
- Proposed T974 is dropped. Migrations are append-only; the architecture sections and build-notes pass stay in T126, which keeps `docs/build-notes.md`.
- T966 and T967 run beside the remaining build: no T966→T974 or T967→T966 edge.
- T120: as edited, deps_add T966, T967, T968, T969.
- T549/T550: deps_add T972 only (T120 already a direct dep).
- T125: no new deps.
- T126: deps_add as proposed with T974 replaced by T972; owns_remove only `app/`, `migrations/`, `scripts/check_duplicates.py`.
- No barrier type exists; deps are plain and transitive (`runner/state.py:456-459`). T971 holds the frontier list once; D-5567's "any later phase 1 task is added here" now points at T971. T971 and T972 are never SKIPPED (SKIPPED satisfies a dep, `runner/state.py:51`).

## Defects to fix in the edits

1. Proposed T973's 10-file cap guarantees a stop (14 server and 6 portals files in today's scan): harness tasks may use 14 files / 800 lines (`scripts/validate_tasks.py:225`).
2. Drop T966→T974 and T967→T966.
3. T549/T550/T125 acceptance: drop "missing reference means unverified and blocks proof" and "obtain the complete pinned checklist… (Q2)"; replace with the Q2 ruling.
4. Same three: delete "enumerate each requirement, path/range, caller… per-crate ledger" (replaces D-3891's line-range method at large cost); keep the claim SHA, scanner exit codes and re-audit-on-change rule.
5. T120, T968, T969: replace the "closing checks… cent-for-cent ledger reconciliation" paragraph with: "calls the journey's shared helper unchanged, so its closing checks run; adds only leak scans and positive controls."
6. T126 goal: restore the original sentence "the documentation pass depends on it and starts only after the overseer records the stage-5 proof." in place of the garbled "Post-proof documentation T498–T514/T551–T555 where stage 6 only…".
7. T125 deps_add `T120`, `T974`: remove.

## Decision text (number assigned by the overseer: D-6334)

D-6334 (plan; PLAN-D21, Fable): stage-5 code cleanup moves ahead of the audits as T971 (all crates but server, the single final-code barrier holding the frontier deps) then T972 (server), each 14 files/800 lines; the sentinel splits into T966 (Rust), T967 (fixtures), T968 (J2), T969 (J3+J4) and T120 (J1 plus aggregate), running beside the build; T549/T550 wait only on T972 and T120; T126 changes no audited code and keeps the Twin run, architecture/build notes and row-5 evidence; `night_count` and `plan_release` stay with their tests; the tagged ASVS 5.0.0 recheck is T140's, and stage-5 audits claim no item-level ASVS certification; T970, T973 and T974 are not created; no test weakened.
