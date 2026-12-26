# PLAN-8N — checks and handoff

**Scope:** static acceptance amendments only, against supplied main plus D-6334. Seven task records; all ten findings addressed; T749 unchanged. D-6335 is temporary, not reserved. The original ZIP was not modified. Applied changes only to a disposable extracted copy, preserving original goals, acceptance text, owns, dependency lists, budgets and existing decisions. No goal replacements, new tasks, owns additions, deps additions or budget amendments. Q1–Q4 are proposals, not granted policy. N10 uses existing D-6295, not a new ruling.

| Task | Owns count | Budget files | Budget lines | Context | New deps |
|---|---:|---:|---:|---:|---|
| T876 | 3 | 3 | 250 | 15% | None |
| T896 | 3 | 3 | 450 | 20% | None |
| T897 | 2 | 2 | 260 | 11% | None |
| T930 | 3 | 3 | 450 | 12% | None |
| T931 | 4 | 4 | 400 | 19% | None |
| T932 | 4 | 4 | 450 | 15% | None |
| T933 | 4 | 4 | 350 | 14% | None |

D-6239 exempts unchanged copied ahead tests only; new or corrected test lines and product changes count. These are plan budgets, not measured implementation diffs; especially T930/T932 may need a measured budget amendment on claim. No runtime feasibility or budget compliance is certified. T932 remains a direct predecessor of T933; no parallel claim. T876 retains T860/T878; T930/T931 retain T734 and T931 retains T925. Before claim confirm landed interfaces and status, and stop on genuine unowned requirements.

## Validator

Baseline command (extracted copy, before amendments): `python scripts/validate_tasks.py`.

```text
Tasks: 910
By type: audit 7, build 562, cleanup 9, docs 35, gate 8, harness 289
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 455, 6 94, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 806, claude-sonnet-5-5 96
Opus reviewer: 897
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0
```

Applied all seven acceptance appends and decision additions in a disposable copy of `kit/tasks.json`; appended the single provisional decision to `docs/decisions.md`. Then ran `python scripts/validate_tasks.py` (exit 0):

```text
Tasks: 910
By type: audit 7, build 562, cleanup 9, docs 35, gate 8, harness 289
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 455, 6 94, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 806, claude-sonnet-5-5 96
Opus reviewer: 897
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0
```

This is graph/schema validation only. No Rust compilation, pytest, PostgreSQL, CI, coverage, Playwright, prompt regeneration, or plan-lock signing was performed. Existing supplied runtime results were not rerun. No external sources. Do not mistake a passing validator for an accepted policy ruling, regenerated prompt, measured implementation budget or green runtime test.

## Application

Reserve the real decision number, obtain Q1–Q4 rulings, reconcile the marked clauses and decision line to the actual choices, then apply via the overseer's normal plan-change path and regenerate prompts/lock as required. Revalidate and check claim status before dispatch. If a stronger scope is chosen or a new ownership/budget requirement is proved, prepare a separate validated amendment rather than forcing the worker to bypass a gate.
