# AGEFIX-PLAN — three-pass preflight notes

## Verdict: conditional GO for plan amendment; HOLD worker claim

The 43 defects are fully mapped to the proposed repair and all 76 exact expected results are in the draft. The supplied execution log corroborates every prediction; the corrected task graph validates. The plan cannot honestly be called implementation-ready until the newline seam scope and policy extensions are approved, T917 is merged, and the draft is re-anchored against that merge. This is a plan/draft deliverable, not an implemented or tested Rust fix.

## Pass results

1. **Requirement and parser pass:** read the review brief, CR-AGE2 matrix, findings, run log, T898/T911 examples, T912 prompt, age.rs grammar, INT-038 and relevant decisions. Found four truncation panics with the same unchecked index, future/time/hedge/mark gaps, and one impossible age.rs-only seam requirement. T912 school work remains untouched.
2. **False purge and conflicts pass:** compared all targeted rule changes against existing TD-INT-61 and TD-INT-20 test tables and scrubber seam tests. Explicit non-age units must win before permissive mark or conjunction boundaries; full age units and separately led valid claims must survive. Correction must retain end position even for adult/no tier, numeric under bounds and generic minor. Repeated prime lookups and recursive corrections need linear/iterative handling. No exact old test expected-value conflict found in inspected tables; policy changes and scrubber output contract remain explicit approval items. No test was changed.
3. **Graph/evidence pass:** reconciled the 76 unique CSV IDs with the supplied Rust run log, checked all 76 draft table rows against the CSV verbatim (input and expected result), checked 45 explicit draft path:line occurrences against existing snapshot files and line counts, and ran the real validator on the baseline, insertion-only and dependency-amended copies. Rechecked concrete test anchor contents and corrected inaccurate line references. New module filename does not yet exist, so it has no fabricated line anchor.

## Confirmed matrix accounting

The CSV's labels, rather than the approximate README breakdown, are authoritative for this accounting:

| CSV classification | Count |
|---|---:|
| Panic (`code`) | 4 |
| False stop | 18 |
| Missed stop | 13 |
| Wrong tier | 8 |
| Unchanged controls | 33 |
| Total | 76 |

All 76 supplied baseline outcomes match the CSV prediction, and 43 differ from the desired result. The brief's 17 false stops / 9 wrong tiers split differs by one from the CSV; total remains 43. False-stop labels include both Under13 and Under18, not every false stop purges. Only Under13 invokes purge; Under18 is still destructive to the request. The logs were supplied by the package, not independently generated in this review.

## Blocking seam and ordering decisions

- AGE2-013 and the same-line contrast become identical at scrub.rs's `render`, which joins all output tokens with spaces (`app/privacy/src/scrub.rs:755`). The detector cannot distinguish them if given only that output. Narrowly allow the new task to own scrub.rs and preserve line boundaries **after** redaction, then consume the boundary in age.rs. No new raw data flow, contact exception, or blanket whitelist. Existing scrubbing tests and real-shaped fake contact contrasts must pass. If this scope exception is refused, AGE2-013 remains blocked; do not misreport 43/43.
- T918 is a temporary free ID in this snapshot. T898 is DONE per brief. T917 owns scrub.rs and T912 already waits for T917; new T918 waits for T898 and T917. T912 owns age.rs, and T862 owns scrub.rs. Both must wait for T918. Check actual runner state and cancel/replan conflicting unstarted leases with authorized overseer process; the package does not include live state.
- Append the single record from TASKS.json to `kit/tasks.json` (the supplied JSON is one object, not the entire task graph). Add `T918` to existing `deps` arrays for T912 and T862 without dropping any existing dependency. Install the draft as `docs/handoff/drafts/T918.md` (substitute actual assigned ID if different), register the new TD vectors in the plan/test design and record approved decision text. Update `claim_first` to place T918 after T917 before T912, and regenerate affected prompts/context budgets and plan lock with project tooling. Ensure generated prompt and task read paths agree. This is an overseer plan amendment, not worker-owned edits. No new D-number allocated here.
- Validator review_areas enum does not permit literal `child safety` (`scripts/validate_tasks.py:58`). Use existing `privacy`, `compliance`, `security`; explicitly make child safety the review subject in goal and acceptance. Both models are Opus 5.5 high worker effort, two Opus rounds as requested. No invented unsupported enum or review-round field; enforce via the acceptance and applicable runner procedure.
- D-6147's unchanged-scrubber scope, D-6148's explicit hedge policy and D-6149's smaller-range/quotation boundaries need the proposed amendment in draft. Exact existing test conflict: none identified statically; do not alter a test to get green. The 33 controls, including accepted residuals, stay binding. T917's future results could change which baseline fails; still run all 76.

## Budget

Three exclusive owned files; shared test module registration and required crate/decision docs are additional physical files under the project's shared-path convention. Proposed cap: 600 changed lines (including deletions for planning conservatism); initial context_pct 0 for generator measurement. Estimate, not measured diff:

| Work | Estimated changed lines |
|---|---:|
| age.rs panic/lexer, birthday/hedge rules, shared exclusion and candidate arbitration, quote pairing | 300–350 |
| scrub.rs render seam (and narrowly necessary safety checks) | 25–55 |
| new exact 76-row regression table, harness and paired edge cases | 125–155 |
| shared module registration/documentation | 15–30 |
| Total | 465–590 |

Very little headroom at the upper estimate. If the complete privacy seam, regression contrasts or integration work cannot fit, halt and request a separate owned follow-up/prerequisite plan amendment, not a fake budget or omitted vector. Existing integration suites must be run; adding new integration files would require declared ownership and a revalidated budget. No implementation diff exists yet.

## Validator evidence

Executed `python3 scripts/validate_tasks.py` from the extracted repo; then `python3 scripts/validate_tasks.py --tasks /tmp/age-raw-tasks.json` and `python3 scripts/validate_tasks.py --tasks /tmp/age-ordered-tasks.json`. Copies contain the proposed T918 record; temporary draft was installed under its intended read path in the extracted working copy. Original ZIP unchanged.

| Run | Tasks | Exit | Errors |
|---|---:|---:|---:|
| Original | 857 | 0 | 0 |
| T918 alone | 858 | 1 | 18 |
| T918 + T912/T862 dependency edges | 858 | 0 | 0 |

Insertion-only errors: T126, T237, T238, T239 and T142 each have three unordered overlaps (broad app/ ownership); T862 has one scrub.rs overlap, T912 has one age.rs overlap, and T918 is unordered before account checkpoint. Both dependency edits together resolve all 18 via the existing downstream graph. Ordered run output:

```text
Tasks: 858
By type: audit 7, build 532, cleanup 9, docs 35, gate 8, harness 267
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 422, 6 75, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 756, claude-sonnet-5-5 94
Opus reviewer: 845
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0
```

The validator passing is a structural graph result only; it does not establish safety or test success. Prompt generation, updated decision/TD documents and plan lock have not been applied to main or verified after regeneration. Run validator again after assigning ID and making actual plan changes. No code changes or Rust compilation/tests in this review.

## Can't tell / release gates

- Actual T917 merged implementation or current live runner/lease state; snapshot has queued tasks but not live state. T918 is provisional.
- Whether every input survives current/future scrub identically, especially new calendar words, emoji, cut names and newline output; supplied log does not establish both ingress paths. The privacy seam must be proved on both direct and scrubbed inputs and real caller paths. Never relax PII removal to make a test green.
- Whether all downstream scrubbed text consumers accept preserved line breaks, including exact string equality, storage and AI paths. Inspected newline tests use contains/cut checks, but this is not a full-runtime compatibility guarantee. If an exact old test conflicts, report path:line and proposed ruling.
- Exact implementation LOC and runtime cost. Long synthetic quote/correction probes and structured Unicode/truncation tests are specified, not executed.
- Whether all existing Rust tests remain green; no build environment or Rust result was used for this preflight. Existing supplied run log proves baseline mismatch accounting only, not future fixes.
- Whether every conceivable age phrasing is recognized: 76 exact vectors and additional contrasts are a bounded regression gate, not a universal language proof.
