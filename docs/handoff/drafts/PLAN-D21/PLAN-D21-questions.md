# PLAN-D21 — policy choices for overseer

The edits adopt the recommended branches. No live task state or official ASVS artifact was supplied; nothing below claims a completed audit or passing product tests.

## Q1 — Retain the tested legacy count or approve an equivalent replacement?

Evidence: `app/businesses/src/tests/account_status.rs:283–305` tests exact 2→1 behavior using `night_count`; `kit/prompts/T126.md:9` originally permits deletion only on no production callers; `docs/test-design.md:68` preserves quiet-hours mutation coverage; D-4052/D-5385 preserve `plan_release` until replacement TD-QH-02 U-level coverage is named.

- **A (recommended, reflected in edits):** retain `night_count` with truthful no-production-caller documentation where needed and retain `plan_release` with D-5385 comment; keep all existing tests unchanged. A tool finding still unresolved must be reported, not ignored.
- B: authorize separate narrowly owned harness regression task to prove exact equivalent BIZ-007 behavior through `covered_night_count` (including tick, town, trade, paused cases), before separately authorized deletion; for `plan_release` independently name and prove every TD-QH-02 unit case. Only after independent review of test equivalence, remove the unused wrapper. Do not approve blanket deletion now.

## Q2 — How is tagged ASVS evidence made available to auditors?

Evidence: `docs/threat-model.md:5,11` names ASVS 5.0.0 and requires recheck against tagged release; it maps sections, not the complete L2 checklist. No complete tagged reference was identified in the supplied archive. `kit/prompts/T125.md:9` requires exact ASVS item evidence.

- **A (recommended):** overseer supplies a pinned, immutable copy of the official ASVS 5.0.0 L2 checklist or explicitly authorizes retrieval from its official tagged release at claim. Record tag/source and digest; if adding a tracked source, use an overseer-approved artifact/location consistent with protected-source rules and regenerate audit read pointers. No worker edits `sources/`.
- B: do not supply external reference yet; auditors can complete spec/threat-model review and report ASVS-only coverage unverified. Stage-5 proof stays held until the required reference and actual review exist. No reduced ASVS certification.

## Q3 — Final-code audit ordering

Evidence: `docs/build-readiness.md:32,42`, `kit/prompts/T125.md:9`, `kit/prompts/T126.md:9,11`; cleanup may touch security paths, so a prior clean audit is not proof of final code. `runner/state.py:457–470` permits early cleanup dependencies only for machine-proof stages; stage 5 is hand-recorded (`runner/proof.py:108`).

- **A (recommended, reflected in edits):** use ordinary harness predecessors T971–T974 for bounded scan cleanup, followed by sentinel and parallel fresh audit, then retain T126 as sole proof-waiting cleanup. This preserves the existing runner proof contract without a cycle or extra proof latch.
- B: keep T126's source cleanup after the audit and authorize a separate final independent delta audit and runner/proof ordering changes. More expensive, and cannot be implemented by adding a dependency on a proof-waiting T126 alone. Never record a pre-cleanup clean audit as final. If repairs arise in A, add separately owned repair and independent re-audit predecessors before T126.

No choice permits weakening privacy, money, consent, accessibility, or any existing passing test. Budget overflow or missing seam is an implementation blocker requiring exact scoped follow-up, not a policy option to omit coverage.
